(function () {
  var KEY = 'cedrolabs-lang';
  function get() { try { return localStorage.getItem(KEY); } catch (e) { return null; } }
  function set(v) { try { localStorage.setItem(KEY, v); } catch (e) {} }

  // Una scelta esplicita col selettore IT | EN viene ricordata.
  document.addEventListener('click', function (e) {
    var a = e.target.closest && e.target.closest('.lang a[hreflang]');
    if (a) set(a.getAttribute('hreflang'));
  });

  // Redirect SOLO se l'utente ha scelto EN col selettore (scelta salvata). Nessun redirect
  // automatico dalla lingua del browser: i crawler (Googlebot e' en-US) devono vedere la pagina IT su /.
  if (document.documentElement.lang !== 'it' || location.pathname !== '/') return;
  if (get() === 'en') location.replace('/en/' + location.hash);
})();
