// Brings a topic or a phase to the top of the conversation when it is out of sight there.
(function () {
  if (window.aureoShow) return;
  window.aureoShow = function (id) {
    // The page is drawn anew first: a topic has closed and another one opened.
    setTimeout(function () {
      var el = document.getElementById(id), box = el && el.closest('.messages'); if (!el || !box) return;
      var gap = parseFloat(getComputedStyle(el).scrollMarginTop) || 0, view = box.getBoundingClientRect();
      var top = el.getBoundingClientRect().top - view.top;
      if (top >= gap && top < view.height * 0.55) return;
      var still = matchMedia('(prefers-reduced-motion: reduce)').matches;
      box.scrollTo({ top: box.scrollTop + top - gap, behavior: still ? 'auto' : 'smooth' });
    }, 60);
  };
})();
