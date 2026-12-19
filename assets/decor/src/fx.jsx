// Burst and shockwave flipbooks for Offbeat: white on transparent, 256x256, 16 frames at 16 fps.
var F = 1 / 16;
function K(prop, pairs) { for (var i = 0; i < pairs.length; i += 2) prop.setValueAtTime(pairs[i] * F, pairs[i + 1]); }
function shapeLayer(comp, name) { var L = comp.layers.addShape(); L.name = name; return L; }
function group(L) { return L.property("Contents").addProperty("ADBE Vector Group"); }
function ellipse(g, size) { var e = g.property("Contents").addProperty("ADBE Vector Shape - Ellipse"); e.property("ADBE Vector Ellipse Size").setValue(size); return e; }
function rect(g, size, pos) { var r = g.property("Contents").addProperty("ADBE Vector Shape - Rect"); r.property("ADBE Vector Rect Size").setValue(size); r.property("ADBE Vector Rect Position").setValue(pos); return r; }
function fill(g) { var f = g.property("Contents").addProperty("ADBE Vector Graphic - Fill"); f.property("ADBE Vector Fill Color").setValue([1, 1, 1]); return f; }
function stroke(g, w) { var s = g.property("Contents").addProperty("ADBE Vector Graphic - Stroke"); s.property("ADBE Vector Stroke Color").setValue([1, 1, 1]); s.property("ADBE Vector Stroke Width").setValue(w); return s; }
function repeater(g, copies, rot) { var r = g.property("Contents").addProperty("ADBE Vector Filter - Repeater"); r.property("ADBE Vector Repeater Copies").setValue(copies); var t = r.property("ADBE Vector Repeater Transform"); t.property("ADBE Vector Rotation").setValue(rot); t.property("ADBE Vector Position").setValue([0, 0]); return r; }
function blur(L, amt) { L.property("Effects").addProperty("Gaussian Blur").property(1).setValue(amt); }
function opacity(L, pairs) { K(L.property("Transform").property("Opacity"), pairs); }

// ---------- burst ----------
var b = app.project.items.addComp("burst", 256, 256, 1, 1, 16);
var flash = shapeLayer(b, "flash"); var fg = group(flash); var fe = ellipse(fg, [80, 80]); fill(fg);
K(fe.property("ADBE Vector Ellipse Size"), [0, [90, 90], 2, [170, 170], 6, [210, 210]]);
opacity(flash, [0, 100, 2, 55, 6, 0]); blur(flash, 22);
var core = shapeLayer(b, "core"); var cg = group(core); var ce = ellipse(cg, [70, 70]); fill(cg);
K(ce.property("ADBE Vector Ellipse Size"), [0, [74, 74], 3, [34, 34], 8, [8, 8]]);
opacity(core, [0, 100, 8, 0]); blur(core, 4);
function rays(name, copies, offset, w0, h0, r0, r1, end, glow) {
  var L = shapeLayer(b, name); var g = group(L); var r = rect(g, [w0, h0], [0, -r0]); fill(g);
  K(r.property("ADBE Vector Rect Position"), [0, [0, -r0], 4, [0, -(r0 + (r1 - r0) * 0.65)], end, [0, -r1]]);
  K(r.property("ADBE Vector Rect Size"), [0, [w0, h0], end, [w0 * 0.35, h0 * 0.55]]);
  repeater(g, copies, 360 / copies);
  L.property("Transform").property("Rotation").setValue(offset);
  opacity(L, [0, glow ? 60 : 100, 3, glow ? 50 : 95, end + 1, 0]);
  if (glow) blur(L, 7);
}
rays("rays-glow", 12, 0, 9, 44, 34, 82, 15, true);
rays("rays", 12, 0, 4, 40, 34, 82, 15, false);
rays("needles", 12, 15, 2, 22, 26, 96, 12, false);

// ---------- shock ----------
var s = app.project.items.addComp("shock", 256, 256, 1, 1, 16);
function ring(name, sizes, width, op, glow) {
  var L = shapeLayer(s, name); var g = group(L); var e = ellipse(g, [30, 30]); var st = stroke(g, width[0]);
  K(e.property("ADBE Vector Ellipse Size"), sizes);
  K(st.property("ADBE Vector Stroke Width"), [0, width[0], 15, width[1]]);
  opacity(L, op); if (glow) blur(L, glow);
}
var big = [0, [24, 24], 3, [120, 120], 7, [180, 180], 11, [210, 210], 15, [222, 222]];
ring("ring-glow", big, [16, 6], [0, 80, 16, 0], 8);
ring("ring", big, [7, 1.5], [0, 100, 9, 75, 16, 0], 0);
ring("trail", [0, [10, 10], 4, [80, 80], 9, [140, 140], 15, [170, 170]], [3, 1], [0, 0, 2, 55, 16, 0], 1.5);
function debris(name, copies, offset, size, r0, r1, end) {
  var L = shapeLayer(s, name); var g = group(L); var r = rect(g, [size, size], [0, -r0]); fill(g);
  K(r.property("ADBE Vector Rect Position"), [0, [0, -r0], 5, [0, -(r0 + (r1 - r0) * 0.7)], end, [0, -r1]]);
  repeater(g, copies, 360 / copies);
  K(L.property("Transform").property("Rotation"), [0, offset, end, offset + 18]);
  opacity(L, [0, 0, 1, 100, end - 4, 80, end + 1, 0]);
}
debris("debris-a", 20, 0, 3.5, 14, 104, 15);
debris("debris-b", 14, 9, 2.5, 10, 86, 13);
debris("debris-c", 9, 23, 4.5, 8, 70, 14);

app.project.save(new File("C:/Users/User/AppData/Local/Temp/claude/s/432803529277/scratchpad/ec/fx.ecproj"));
writeLn("ok");


