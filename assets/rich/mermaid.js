// Draws a Mermaid diagram in the colours of the app, and again when the theme changes.
(function () {
  var box = document.getElementById('box'), turn = 0;
  function v(n) { return getComputedStyle(document.documentElement).getPropertyValue(n).trim(); }
  function colours() {
    var fg = v('--fg'), line = v('--arrow'), t = {
      background: 'transparent', fontFamily: 'system-ui,-apple-system,Roboto,"Segoe UI",sans-serif', fontSize: '14px',
      primaryColor: v('--purple-bg'), primaryBorderColor: v('--purple'), primaryTextColor: v('--purple-fg'),
      secondaryColor: v('--teal-bg'), secondaryBorderColor: v('--teal'), secondaryTextColor: v('--teal-fg'),
      tertiaryColor: v('--grey-bg'), tertiaryBorderColor: v('--grey'), tertiaryTextColor: v('--grey-fg'),
      lineColor: line, textColor: fg, titleColor: fg, edgeLabelBackground: v('--page'),
      clusterBkg: 'transparent', clusterBorder: v('--line'), nodeTextColor: v('--purple-fg'),
      actorBkg: v('--purple-bg'), actorBorder: v('--purple'), actorTextColor: v('--purple-fg'), actorLineColor: line,
      signalColor: line, signalTextColor: fg, labelBoxBkgColor: v('--grey-bg'), labelBoxBorderColor: v('--grey'), labelTextColor: v('--grey-fg'), loopTextColor: fg,
      noteBkgColor: v('--amber-bg'), noteBorderColor: v('--amber'), noteTextColor: v('--amber-fg'),
      activationBkgColor: v('--teal-bg'), activationBorderColor: v('--teal'), sequenceNumberColor: v('--page'),
      sectionBkgColor: v('--card'), altSectionBkgColor: 'transparent', sectionBkgColor2: v('--card'), gridColor: v('--line'),
      taskBkgColor: v('--purple-bg'), taskBorderColor: v('--purple'), taskTextColor: v('--purple-fg'), taskTextOutsideColor: fg, taskTextLightColor: v('--purple-fg'), taskTextDarkColor: fg,
      activeTaskBkgColor: v('--teal-bg'), activeTaskBorderColor: v('--teal'), doneTaskBkgColor: v('--grey-bg'), doneTaskBorderColor: v('--grey'),
      critBkgColor: v('--red-bg'), critBorderColor: v('--red'), todayLineColor: v('--red'),
      classText: v('--purple-fg'), attributeBackgroundColorOdd: 'transparent', attributeBackgroundColorEven: v('--card'), pieTitleTextColor: fg, pieSectionTextColor: fg, pieLegendTextColor: fg, pieStrokeColor: v('--page'), pieOuterStrokeColor: v('--line'), pieOpacity: '1'
    };
    ['teal', 'purple', 'blue', 'amber', 'red', 'green', 'grey'].forEach(function (n, i) { t['pie' + (i + 1)] = t['cScale' + i] = t['git' + i] = v('--' + n + '-bg'); t['cScaleLabel' + i] = v('--' + n + '-fg'); t['cScalePeer' + i] = v('--' + n); });
    return t;
  }
  window.aureoDraw = function () {
    if (!window.mermaid) return window.aureoFail('The drawing library did not start.');
    var mine = ++turn;
    mermaid.initialize({ startOnLoad: false, suppressErrorRendering: true, securityLevel: 'strict', theme: 'base', themeCSS: '.node rect, rect.actor, .note { rx: 8px; ry: 8px; } text.er { fill: ' + v('--fg') + '; }', themeVariables: colours(), htmlLabels: false, flowchart: { htmlLabels: false, curve: 'linear', useMaxWidth: true }, class: { htmlLabels: false }, sequence: { mirrorActors: false, wrap: true }, gantt: { axisFormat: '%d %b' } });
    mermaid.render('d' + mine, SRC).catch(function (e) { if (!MEND) throw e; return mermaid.render('m' + mine, MEND).catch(function () { throw e; }); }).then(function (r) {
      if (mine !== turn) return;
      box.innerHTML = r.svg;
      var svg = box.querySelector('svg'), b = svg.viewBox.baseVal, wide = Math.ceil(b.width);
      // As wide as the text at most, and not blown up when it is small.
      svg.removeAttribute('height'); svg.style.cssText = 'display:block;margin:0 auto;width:100%;height:auto;max-width:' + Math.round(wide * 1.15) + 'px';
      // Dates of a time plan that repeat or would run into each other are left out.
      var end = -1e9, said = '';
      svg.querySelectorAll('.grid .tick text').forEach(function (t) {
        var r = t.getBoundingClientRect();
        if (t.textContent === said || r.left < end + 6) t.remove(); else { end = r.right; said = t.textContent; }
      });
      var copy = svg.cloneNode(true); copy.removeAttribute('style'); copy.setAttribute('width', b.width); copy.setAttribute('height', b.height);
      window.aureoSend({ aureoSvg: new XMLSerializer().serializeToString(copy) }); window.aureoWait = 0; window.aureoSize();
    }).catch(function (e) { if (mine === turn) { box.textContent = ''; window.aureoFail(e); } });
  };
})();
