//! Modifica l'occorrenza disegnata, anche quando altre pagine riusano gli stessi oggetti PDF.

use std::{collections::BTreeMap, sync::Arc};

use lopdf::{content::{Content, Operation}, Dictionary, Document, Object, ObjectId, Stream};

use super::{annot, fonts::{deref, dict_of}, geom::{invert, mul, Geom}, text::{self, ImageUse, TextPage}, Rect};

#[derive(Clone, Debug)]
pub struct Change {
    pub rect: Rect,
    pub data: Option<Arc<Vec<u8>>>,
}

#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub index: usize,
    pub rect: Rect,
}

fn bounds(u: &ImageUse) -> Rect {
    let (a, b) = u.quad.iter().fold((u.quad[0], u.quad[0]), |(a, b), &(x, y)| {
        ((a.0.min(x), a.1.min(y)), (b.0.max(x), b.1.max(y)))
    });
    Rect::between(a, b)
}

fn supported(u: &ImageUse) -> bool {
    let r = bounds(u);
    u.id.is_some() && invert(&u.ctm).is_some()
        && [r.x, r.y, r.w, r.h].into_iter().all(f32::is_finite)
        && r.w > 0.1 && r.h > 0.1
}

fn writable(tp: &TextPage) -> bool {
    tp.complete && tp.ops.values().all(|ops| !ops.iter().any(|op| op.operator == "BI"))
}

pub fn targets(tp: &TextPage) -> Vec<Target> {
    if !writable(tp) {
        return Vec::new();
    }
    tp.images.iter().enumerate().filter(|(_, u)| supported(u)).map(|(index, u)| Target {
        index,
        rect: bounds(u),
    }).collect()
}

type Patch<'a> = (&'a [usize], &'a ImageUse, &'a Option<Change>);

pub(super) fn apply(doc: &mut Document, page: ObjectId, changes: &BTreeMap<usize, &Option<Change>>) -> Result<(), String> {
    let tp = TextPage::read(doc, page);
    if !writable(&tp) {
        return Err("Il contenuto della pagina non si può riscrivere.".into());
    }
    let mut patches = Vec::new();
    for (&index, &change) in changes {
        let u = tp.images.get(index).filter(|u| supported(u)).ok_or("Immagine del PDF non modificabile.")?;
        let path = u.parents.iter().copied().chain(std::iter::once(u.op)).collect::<Vec<_>>();
        patches.push((path, u, change));
    }
    let patches = patches.iter().map(|(p, u, c)| (p.as_slice(), *u, *c)).collect::<Vec<_>>();
    let geom = Geom::of(doc, page);
    let mut resources = text::page_resources(doc, page);
    let bytes = rewrite(doc, &geom, &mut resources, &tp.ops[&text::Cont::Page], &patches)?;
    let id = doc.add_object(Stream::new(Dictionary::new(), bytes));
    let dict = doc.get_dictionary_mut(page).map_err(|e| e.to_string())?;
    dict.set("Contents", id);
    dict.set("Resources", resources);
    dict.remove(b"Thumb");
    Ok(())
}

fn rewrite(doc: &mut Document, geom: &Geom, resources: &mut Dictionary, ops: &[Operation], patches: &[Patch<'_>]) -> Result<Vec<u8>, String> {
    let mut by_op = BTreeMap::<usize, Vec<Patch<'_>>>::new();
    for &(path, u, change) in patches {
        let (&first, rest) = path.split_first().ok_or("Posizione dell'immagine assente.")?;
        by_op.entry(first).or_default().push((rest, u, change));
    }
    let mut out = Vec::with_capacity(ops.len());
    for (i, op) in ops.iter().enumerate() {
        let Some(targets) = by_op.remove(&i) else {
            out.push(op.clone());
            continue;
        };
        let (remaining, image, change) = targets[0];
        if op.operator != "Do" {
            return Err("Il disegno del PDF è cambiato.".into());
        }
        if !remaining.is_empty() {
            let name = op.operands.first().and_then(|o| o.as_name().ok()).ok_or("Oggetto del PDF senza nome.")?;
            let mut form = resources.get(b"XObject").ok().and_then(|o| dict_of(doc, o))
                .and_then(|d| d.get(name).ok()).and_then(|o| deref(doc, o))
                .and_then(|o| o.as_stream().ok()).cloned().ok_or("Oggetto del PDF non leggibile.")?;
            let mut sub = form.dict.get(b"Resources").ok().and_then(|r| dict_of(doc, r)).cloned().unwrap_or_else(|| resources.clone());
            let bytes = form.decompressed_content().map_err(|e| e.to_string())?;
            let inner = text::decode_ops(&bytes).ok_or("Contenuto dell'oggetto non leggibile.")?;
            form.set_plain_content(rewrite(doc, geom, &mut sub, &inner, &targets)?);
            form.dict.set("Resources", sub);
            let id = doc.add_object(form);
            out.push(Operation::new("Do", vec![resource(doc, resources, id)]));
        } else if let Some(change) = change {
            let mut draw = op.clone();
            if let Some(data) = &change.data {
                let id = annot::image_object(doc, data)?;
                draw.operands[0] = resource(doc, resources, id);
            }
            let orig = bounds(image);
            // Una sostituta si disegna sempre dritta nel verso della pagina vista: non eredita la rotazione
            // (o il ribaltamento) della vecchia, che sulle pagine ruotate la farebbe comparire girata.
            let upright = change.data.is_some();
            if upright || orig != change.rect {
                let dest = change.rect;
                if ![dest.x, dest.y, dest.w, dest.h].into_iter().all(f32::is_finite) || dest.w <= 0.1 || dest.h <= 0.1 {
                    return Err("Dimensioni dell'immagine non valide.".into());
                }
                let [bl, br, _, tl] = if upright {
                    [(dest.x, dest.bottom()), (dest.right(), dest.bottom()), (dest.right(), dest.y), (dest.x, dest.y)]
                        .map(|(x, y)| geom.to_file(x, y))
                } else {
                    image.quad.map(|(x, y)| {
                        geom.to_file(dest.x + (x - orig.x) / orig.w * dest.w, dest.y + (y - orig.y) / orig.h * dest.h)
                    })
                };
                let m = [br.0 - bl.0, br.1 - bl.1, tl.0 - bl.0, tl.1 - bl.1, bl.0, bl.1];
                let relative = mul(&m, &invert(&image.ctm).ok_or("Trasformazione dell'immagine non valida.")?);
                if !relative.into_iter().all(f32::is_finite) {
                    return Err("Trasformazione dell'immagine fuori misura.".into());
                }
                out.push(Operation::new("q", vec![]));
                out.push(Operation::new("cm", relative.into_iter().map(Object::Real).collect()));
                out.push(draw);
                out.push(Operation::new("Q", vec![]));
            } else {
                out.push(draw);
            }
        }
    }
    if !by_op.is_empty() {
        return Err("Posizione dell'immagine non trovata.".into());
    }
    Content { operations: out }.encode().map_err(|e| e.to_string())
}

fn resource(doc: &Document, resources: &mut Dictionary, id: ObjectId) -> Object {
    let mut xobjects = resources.get(b"XObject").ok().and_then(|o| dict_of(doc, o)).cloned().unwrap_or_default();
    let mut name = format!("CedroEditImage{}", id.0).into_bytes();
    while xobjects.has(&name) {
        name.push(b'_');
    }
    xobjects.set(name.clone(), id);
    resources.set("XObject", xobjects);
    Object::Name(name)
}
