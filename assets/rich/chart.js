// Draws a chart with the colours of the app where it was not given any, and again when the theme
// changes.
(function () {
  var box = document.getElementById('box'), chart = null, NAMES = ['teal', 'purple', 'blue', 'amber', 'red', 'green', 'grey'];
  function v(n) { return getComputedStyle(document.documentElement).getPropertyValue(n).trim(); }
  function tone(c) { return typeof c === 'string' && NAMES.indexOf(c.toLowerCase()) >= 0 ? v('--' + c.toLowerCase()) : c; }
  function own(c) { return Array.isArray(c) ? c.map(tone) : tone(c); }
  function part(o, k) { return o[k] = o[k] || {}; }
  window.aureoDraw = function () {
    if (!window.Chart) return window.aureoFail('The drawing library did not start.');
    try {
      var cfg = JSON.parse(JSON.stringify(SRC && typeof SRC === 'string' ? JSON.parse(SRC) : SRC)), o = part(cfg, 'options'), p = part(o, 'plugins');
      var round = /^(pie|doughnut|polarArea)$/.test(cfg.type), sets = cfg.data.datasets, soft = v('--muted'), still = matchMedia('(prefers-reduced-motion: reduce)').matches;
      Chart.defaults.color = soft; Chart.defaults.borderColor = v('--line'); Chart.defaults.font.family = 'system-ui,-apple-system,Roboto,"Segoe UI",sans-serif'; Chart.defaults.font.size = 12;
      sets.forEach(function (d, i) {
        var c = v('--' + NAMES[i % NAMES.length]), kind = d.type || cfg.type, line = kind === 'line' || kind === 'radar' || kind === 'scatter';
        d.backgroundColor = d.backgroundColor ? own(d.backgroundColor) : round ? (d.data || []).map(function (_, k) { return v('--' + NAMES[k % NAMES.length]); }) : line ? 'color-mix(in srgb, ' + c + ' 14%, transparent)' : c;
        d.borderColor = round ? v('--page') : d.borderColor ? own(d.borderColor) : c;
        if (d.borderWidth == null) d.borderWidth = round || line ? 2 : 0;
        if (kind === 'bar') { if (d.borderRadius == null) d.borderRadius = 5; if (d.maxBarThickness == null) d.maxBarThickness = 44; }
        if (line) { if (d.pointRadius == null) d.pointRadius = 3; if (d.pointBackgroundColor == null) d.pointBackgroundColor = c; if (d.tension == null) d.tension = .25; }
      });
      // color-mix is for the page; the canvas gets what it comes out as.
      var probe = document.createElement('i'); box.appendChild(probe);
      sets.forEach(function (d) { if (typeof d.backgroundColor === 'string') { probe.style.color = d.backgroundColor; d.backgroundColor = getComputedStyle(probe).color; } });
      o.animation = still || chart ? false : { duration: 350 }; o.responsive = true; o.maintainAspectRatio = false;
      var legend = part(p, 'legend'); if (legend.display == null) legend.display = round || sets.length > 1; if (!legend.position) legend.position = 'bottom';
      var words = part(legend, 'labels'); words.color = soft; words.usePointStyle = true; words.boxWidth = words.boxHeight = 7; words.padding = 16;
      var title = part(p, 'title'); if (title.text && title.display == null) title.display = true; title.color = v('--fg'); title.font = { size: 15, weight: '600' };
      var tip = part(p, 'tooltip'); tip.backgroundColor = v('--fg'); tip.titleColor = tip.bodyColor = tip.footerColor = v('--page'); tip.padding = 10; tip.cornerRadius = 10; tip.boxPadding = 4;
      // Money and shares of an Excel file: the sign stands at every number.
      var unit = typeof cfg.unit === 'string' ? cfg.unit : '';
      var say = function (n) { var t = Math.abs(n).toLocaleString(undefined, { maximumFractionDigits: 2 }); return (n < 0 ? '-' : '') + (unit === '%' ? t + unit : unit + t); };
      if (unit) part(tip, 'callbacks').label = function (c) { var n = typeof c.parsed === 'number' ? c.parsed : o.indexAxis === 'y' ? c.parsed.x : c.parsed.y != null ? c.parsed.y : c.parsed.r; return ' ' + (round ? c.label : c.dataset.label || c.label) + ': ' + say(n); };
      var s = round ? {} : part(o, 'scales');
      if (!round && cfg.type !== 'radar') ['x', 'y'].forEach(function (a) {
        var ax = part(s, a), grid = part(ax, 'grid'), across = (a === 'x') === (o.indexAxis !== 'y'); if (grid.display == null) grid.display = !across;
        grid.color = v('--line'); part(ax, 'border').display = false; part(ax, 'ticks').color = soft; part(ax, 'title').color = soft;
        if (unit && !across && !ax.ticks.callback) ax.ticks.callback = say;
        if (!across && ax.beginAtZero == null && cfg.type === 'bar') ax.beginAtZero = true;
      });
      if (cfg.type === 'radar') { var r = part(s, 'r'); part(r, 'ticks').backdropColor = 'transparent'; part(r, 'grid').color = part(r, 'angleLines').color = v('--line'); }
      var many = (cfg.data.labels || []).length;
      box.style.cssText = 'position:relative;height:' + (o.indexAxis === 'y' ? Math.min(420, 60 + many * 28) : 228) + 'px';
      if (chart) chart.destroy(); box.textContent = '';
      var c = document.createElement('canvas'); box.appendChild(c); chart = new Chart(c, cfg); window.aureoWait = 0; window.aureoSize();
      setTimeout(function () { try { window.aureoSend({ aureoPng: c.toDataURL('image/png') }); } catch (e) {} }, 500);
    } catch (e) { box.textContent = ''; box.style.height = '0'; window.aureoFail(e); }
  };
})();
