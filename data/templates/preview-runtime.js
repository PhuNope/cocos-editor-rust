// Scene preview runtime written by the editor's build. It draws the editor's scene (sprites,
// labels, graphics, particles) at the design resolution, letterboxed, and reacts to clicks on
// buttons. Game scripts (TypeScript) run when the custom Cocos engine is connected (engine/).
(function () {
  'use strict';
  var data = window.__PREVIEW_DATA__;
  var scene = data.scene;
  var W = data.design.width, H = data.design.height;
  var canvas = document.getElementById('view');
  var ctx = canvas.getContext('2d');
  var images = {};
  var logEl = document.getElementById('log');
  document.getElementById('info').textContent =
    data.project + ' · ' + scene.name + ' · ' + W + '×' + H + ' · defines: ' + data.defines.join(', ');

  function log(t) { logEl.textContent = t; console.log('[preview] ' + t); }
  function val(p) { return p == null ? undefined : (p.t === 'array' ? p.v.map(val) : p.v); }
  function prop(c, k, d) { var v = val(c.props[k]); return v === undefined ? d : v; }
  function rgba(c, a) { c = c || { r: 255, g: 255, b: 255, a: 255 }; return 'rgba(' + c.r + ',' + c.g + ',' + c.b + ',' + ((c.a / 255) * (a == null ? 1 : a)) + ')'; }
  function comp(n, type) { for (var i = 0; i < n.components.length; i++) if (n.components[i].type_id === type && n.components[i].enabled) return n.components[i]; return null; }
  function node(id) { return scene.nodes[String(id)]; }

  // 2D affine [a b c d tx ty] like the editor's Affine2.
  function local(n) {
    var r = (n.rotation.z || 0) * Math.PI / 180, s = Math.sin(r), c = Math.cos(r);
    return [c * n.scale.x, s * n.scale.x, -s * n.scale.y, c * n.scale.y, n.position.x, n.position.y];
  }
  function mul(m, o) {
    return [m[0] * o[0] + m[2] * o[1], m[1] * o[0] + m[3] * o[1], m[0] * o[2] + m[2] * o[3], m[1] * o[2] + m[3] * o[3],
      m[0] * o[4] + m[2] * o[5] + m[4], m[1] * o[4] + m[3] * o[5] + m[5]];
  }

  // Visit active nodes in hierarchy order with their world transforms.
  function visit(fn) {
    var root = node(scene.root);
    (function walk(n, m) {
      for (var i = 0; i < n.children.length; i++) {
        var ch = node(n.children[i]);
        if (!ch || !ch.active) continue;
        var w = mul(m, local(ch));
        fn(ch, w);
        walk(ch, w);
      }
    })(root, [1, 0, 0, 1, 0, 0]);
  }

  function rectOf(n, def) {
    var ut = comp(n, 'cc.UITransform');
    var size = ut ? prop(ut, 'contentSize', { x: def[0], y: def[1] }) : { x: def[0], y: def[1] };
    var anc = ut ? prop(ut, 'anchorPoint', { x: 0.5, y: 0.5 }) : { x: 0.5, y: 0.5 };
    return { x: -anc.x * size.x, y: -anc.y * size.y, w: size.x, h: size.y };
  }

  function image(uuid) {
    if (!uuid) return null;
    if (images[uuid]) return images[uuid].complete ? images[uuid] : null;
    var url = data.assets[uuid];
    if (!url) return null;
    var im = new Image(); im.src = url; images[uuid] = im; return null;
  }

  function background() {
    var color = { r: 51, g: 51, b: 51, a: 255 };
    visit(function (n) { var cam = comp(n, 'cc.Camera'); if (cam && val(cam.props.clearColor)) color = val(cam.props.clearColor); });
    return color;
  }

  var view = { s: 1, ox: 0, oy: 0 };
  var buttons = [];
  var hover = null, pressed = null, t0 = performance.now();
  var stats = document.getElementById('stats');

  function frame(now) {
    var dpr = window.devicePixelRatio || 1;
    var cw = canvas.clientWidth, ch = canvas.clientHeight;
    if (canvas.width !== cw * dpr || canvas.height !== ch * dpr) { canvas.width = cw * dpr; canvas.height = ch * dpr; }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.fillStyle = '#111'; ctx.fillRect(0, 0, cw, ch);
    view.s = Math.min(cw / W, ch / H); view.ox = (cw - W * view.s) / 2; view.oy = (ch - H * view.s) / 2;
    ctx.save();
    ctx.beginPath(); ctx.rect(view.ox, view.oy, W * view.s, H * view.s); ctx.clip();
    ctx.fillStyle = rgba(background()); ctx.fillRect(view.ox, view.oy, W * view.s, H * view.s);
    buttons = [];
    var drawn = 0, time = (now - t0) / 1000;
    visit(function (n, m) {
      // Design space (y up) -> screen (y down).
      ctx.setTransform(dpr * view.s, 0, 0, -dpr * view.s, dpr * view.ox, dpr * (view.oy + H * view.s));
      ctx.transform(m[0], m[1], m[2], m[3], m[4], m[5]);
      var sp = comp(n, 'cc.Sprite');
      if (sp) {
        var r = rectOf(n, [40, 40]), tint = val(sp.props.color);
        if (pressed === n.id && comp(n, 'cc.Button')) tint = { r: tint.r * 0.8, g: tint.g * 0.8, b: tint.b * 0.8, a: tint.a };
        else if (hover === n.id && comp(n, 'cc.Button')) tint = { r: Math.min(255, tint.r * 1.12), g: Math.min(255, tint.g * 1.12), b: Math.min(255, tint.b * 1.12), a: tint.a };
        var im = image(val(sp.props.spriteFrame));
        if (im) { ctx.save(); ctx.scale(1, -1); ctx.drawImage(im, r.x, -r.y - r.h, r.w, r.h); ctx.restore(); }
        else { ctx.fillStyle = rgba(tint); ctx.fillRect(r.x, r.y, r.w, r.h); }
        drawn++;
      }
      var g = comp(n, 'cc.Graphics');
      if (g) {
        var gr = rectOf(n, [100, 100]);
        ctx.fillStyle = rgba(val(g.props.fillColor)); ctx.strokeStyle = rgba(val(g.props.strokeColor)); ctx.lineWidth = prop(g, 'lineWidth', 1);
        ctx.beginPath();
        if (prop(g, 'shape', 0) === 1) ctx.ellipse(gr.x + gr.w / 2, gr.y + gr.h / 2, gr.w / 2, gr.h / 2, 0, 0, Math.PI * 2);
        else ctx.rect(gr.x, gr.y, gr.w, gr.h);
        ctx.fill(); if (ctx.lineWidth > 0) ctx.stroke();
        drawn++;
      }
      var p = comp(n, 'cc.ParticleSystem2D');
      if (p) {
        var count = Math.min(400, prop(p, 'totalParticles', 150)), life = Math.max(0.1, prop(p, 'life', 1));
        var spd = prop(p, 'speed', 180), ang = prop(p, 'angle', 90) * Math.PI / 180, pv = prop(p, 'posVar', { x: 40, y: 40 });
        ctx.fillStyle = rgba(val(p.props.startColor), 0.8);
        for (var i = 0; i < count / 3; i++) {
          var seed = Math.sin(i * 91.7) * 43758.5, f = seed - Math.floor(seed);
          var age = ((time + f * life) % life) / life;
          var x = (f - 0.5) * 2 * pv.x + Math.cos(ang) * spd * age * life * 0.3;
          var y = (Math.sin(i * 13.1) * pv.y) + Math.sin(ang) * spd * age * life * 0.3;
          ctx.globalAlpha = 1 - age; ctx.beginPath(); ctx.arc(x, y, 2.5, 0, Math.PI * 2); ctx.fill();
        }
        ctx.globalAlpha = 1; drawn++;
      }
      var lb = comp(n, 'cc.Label');
      if (lb) {
        var lr = rectOf(n, [100, 40]), size = prop(lb, 'fontSize', 40), align = prop(lb, 'horizontalAlign', 1);
        ctx.save(); ctx.scale(1, -1);
        ctx.font = (prop(lb, 'isItalic', false) ? 'italic ' : '') + (prop(lb, 'isBold', false) ? 'bold ' : '') + size + 'px system-ui, sans-serif';
        ctx.fillStyle = rgba(val(lb.props.color));
        ctx.textAlign = ['left', 'center', 'right'][align] || 'center'; ctx.textBaseline = 'middle';
        var tx = align === 0 ? lr.x : align === 2 ? lr.x + lr.w : lr.x + lr.w / 2;
        String(prop(lb, 'string', '')).split('\n').forEach(function (line, k, all) {
          ctx.fillText(line, tx, -(lr.y + lr.h / 2) + (k - (all.length - 1) / 2) * prop(lb, 'lineHeight', size));
        });
        ctx.restore(); drawn++;
      }
      if (comp(n, 'cc.Button')) buttons.push({ n: n, m: m, r: rectOf(n, [100, 40]) });
    });
    ctx.restore();
    if (stats.checked) {
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.fillStyle = 'rgba(0,0,0,0.6)'; ctx.fillRect(view.ox + 6, view.oy + 6, 170, 46);
      ctx.fillStyle = '#9f9'; ctx.font = '12px monospace';
      ctx.fillText('Draws: ' + drawn, view.ox + 14, view.oy + 24);
      ctx.fillText('Nodes: ' + (Object.keys(scene.nodes).length - 1), view.ox + 14, view.oy + 42);
    }
    requestAnimationFrame(frame);
  }

  // Screen point -> the topmost button under it.
  function hit(ev) {
    var b = canvas.getBoundingClientRect();
    var dx = (ev.clientX - b.left - view.ox) / view.s, dy = H - (ev.clientY - b.top - view.oy) / view.s;
    for (var i = buttons.length - 1; i >= 0; i--) {
      var m = buttons[i].m, r = buttons[i].r, det = m[0] * m[3] - m[1] * m[2];
      if (!det) continue;
      var x = dx - m[4], y = dy - m[5];
      var lx = (m[3] * x - m[2] * y) / det, ly = (-m[1] * x + m[0] * y) / det;
      if (lx >= r.x && lx <= r.x + r.w && ly >= r.y && ly <= r.y + r.h) return buttons[i].n;
    }
    return null;
  }
  canvas.addEventListener('mousemove', function (e) { var h = hit(e); hover = h ? h.id : null; canvas.style.cursor = h ? 'pointer' : 'default'; });
  canvas.addEventListener('mousedown', function (e) { var h = hit(e); pressed = h ? h.id : null; });
  canvas.addEventListener('mouseup', function (e) { var h = hit(e); if (h && h.id === pressed) log('Button clicked: ' + h.name); pressed = null; });
  log('Scripts run with the custom engine; this preview shows the scene.');
  requestAnimationFrame(frame);
})();
