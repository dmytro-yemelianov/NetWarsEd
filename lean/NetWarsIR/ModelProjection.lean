import NetWarsIR.Missile

namespace NetWarsIR.Spatial

-- 073e: 16-bit basis vectors use the original wrapped 32-bit dot product.
private def matrixDot (camera object : Basis) : N :=
  .narrow 16 (.shift 14 (.narrow 32 (sum (axes.map fun a =>
    times (r (.basis camera a)) (r (.observerBasis object a))))))

-- 082c: object-level clipping and the 073e camera/model orientation matrix.
-- hit: 0 = outside, 1 = distant point, 2 = project model vertices.
def modelView : Stmt := .sequence [
  contactProjection,
  .assign .hit (n 0),
  .assign (temp 0) (.narrow 16 (times (r (temp 2)) (n 2))),
  .branch (all [
    .lt (n 512) (r (temp 3)),
    .not (.lt (r (temp 3)) (r (temp 1))),
    .not (.lt (r (temp 1)) (.narrow 16 (neg (r (temp 3))))),
    .not (.lt (r (temp 3)) (r (temp 0))),
    .not (.lt (r (temp 0)) (.narrow 16 (neg (r (temp 3)))))])
    (.sequence [
      .assign .hit (.choose (negative (r .range)) (n 1) (n 2)),
      .assign .targetActive (.quot (times (r (temp 1)) (n 512)) (r (temp 3))),
      .assign .health (.quot (times (r (temp 2)) (n 384)) (r (temp 3))),
      .sequence ([Basis.right, .up, .forward].zip [Field.shotPos, Field.shotVel, Field.impactVel] |>.flatMap
        (fun (camera, row) => [Basis.right, .up, .forward].zip axes |>.map
          (fun (object, a) => .assign (row a) (matrixDot camera object))))]) noop]

-- 09bc..0ab8: project one vertex for a visible, non-point model. The two
-- supported model exponents are 0 and 1, so the only negative depth shift is -1.
def modelVertex : Stmt := Id.run do
  let shifted (a : Axis) : N := .narrow 16 (.scale (r (.starDirection a)) (r .range))
  let project (row : Axis → Field) (center : Axis) : N := .narrow 16
    (.add (r (.impactVel center)) (.narrow 16 (.shift 14 (.narrow 32
      (sum (axes.map fun a => times (r (row a)) (shifted a)))))))
  let diff : N := .narrow 16 (.sub (r .range) (r .modelExponent))
  let depth : N := (List.range 9).foldr (fun (shift : Nat) acc =>
    .choose (.eq diff (n (Int.ofNat shift)))
      (if shift == 0 then r (temp 3) else .shift shift (r (temp 3))) acc) (n 0)
  return .sequence [
    .assign (temp 1) (project .targetPos .x),
    .assign (temp 2) (project .observerPos .y),
    .assign (temp 3) (project .relative .z),
    .assign .hit (n 0), .assign (.shotVel .x) (n 0),
    .branch (.lt (n 512) (r (temp 3))) (.sequence [
      .assign .hit (n 1),
      .assign (.shotPos .x) (.narrow 16 (.quot (times (r (temp 1)) (n 512)) (r (temp 3)))),
      .assign (.shotPos .y) (.narrow 16 (.quot (times (r (temp 2)) (n 384)) (r (temp 3)))),
      .assign (.shotPos .z) (r (temp 3)),
      .assign (.shotVel .x) (.choose (negative diff) (times (r (temp 3)) (n 2)) depth)]) noop]

-- 118a: projectile/impact presentation. Outputs hit, kind in health,
-- color in ammo, screen x/y in shot position and depth/outer/inner in shot velocity.
def projectileProjection : Stmt := Id.run do
  let rightShift : N := (List.range 9).foldr (fun (shift : Nat) acc =>
    .choose (.eq (r .range) (n (Int.ofNat shift)))
      (if shift == 0 then r (temp 3) else .shift shift (r (temp 3))) acc) (n 0)
  let leftCount : N := .low 5 (neg (r .range))
  let leftShift : N := (List.range 16).foldr (fun (shift : Nat) acc =>
    .choose (.eq leftCount (n (Int.ofNat shift)))
      (if shift == 0 then .narrow 16 (r (temp 3)) else
        .narrow 16 (times (r (temp 3)) (n (Int.ofNat (2 ^ shift))))) acc) (n 0)
  let mask : N := .low 3 (r .targetActive)
  return .sequence [
    contactProjection,
    .assign .hit (n 0),
    .branch (all [
      .lt (n 512) (r (temp 3)),
      .not (.lt (r (temp 3)) (r (temp 1))),
      .not (.lt (r (temp 1)) (.narrow 16 (neg (r (temp 3))))),
      .not (.lt (r (temp 3)) (r (temp 2))),
      .not (.lt (r (temp 2)) (.narrow 16 (neg (r (temp 3)))))])
      (.sequence [
        .assign (.shotPos .x) (.narrow 16 (.quot (times (r (temp 1)) (n 512)) (r (temp 3)))),
        .assign (.shotPos .y) (.narrow 16 (.quot (times (r (temp 2)) (n 384)) (r (temp 3)))),
        .assign (temp 0) (.choose (negative (r .range)) leftShift rightShift),
        .branch (.and (positive (r (temp 0)))
          (.not (.and (negative (r .targetActive)) (negative (r .range)))))
          (.sequence [
            .assign .hit (n 1),
            .branch (negative (r .targetActive)) (.sequence [
              .assign .health (n 1), .assign .ammo (n 12),
              .assign (.shotVel .x) (.narrow 16 (minus (r (temp 0)) (n 256))),
              .assign (.shotVel .y) (.narrow 16 (.quot (times (plus (times mask (n 4)) (n 36)) (n 512)) (r (temp 0)))),
              .assign (.shotVel .z) (.narrow 16 (.quot (times (times mask (n 8)) (n 512)) (r (temp 0))))])
              (.sequence [
                .assign .health (n 0),
                .assign .ammo (.choose (.lt (n 255) (.low 9 (r .targetActive))) (n 14) (n 15)),
                .assign (.shotVel .x) (r (temp 0)),
                .assign (.shotVel .y) (.narrow 16 (.quot (n 16384) (r (temp 0)))),
                .assign (.shotVel .z) (n 0)])]) noop]) noop]

-- 2fb7 consumes cached view-space center words and a relative scale.
-- Its 16-bit SAR masks the count to five bits; counts 16..31 sign-fill.
def radarBlip : Stmt := Id.run do
  let sar (a : Axis) (count : N) : N :=
    (List.range 16).foldr (fun (shift : Nat) acc =>
      .choose (.eq count (n (Int.ofNat shift)))
        (if shift == 0 then r (.starDirection a) else .shift shift (r (.starDirection a))) acc)
      (.choose (negative (r (.starDirection a))) (n (-1)) (n 0))
  let count := r (temp 0)
  let forwardCount := .low 5 (plus count (n 1))
  return .sequence [
    .assign .hit (n 0),
    .branch (.not (.lt (r .range) (r .targetActive))) (.sequence [
      .assign (temp 0) (.low 5 (plus (minus (r .range) (r .targetActive)) (n 8))),
      .assign (.shotPos .x) (.narrow 16 (plus (sar .x count) (n 232))),
      .assign (.shotPos .z) (.narrow 16 (minus (n 110) (sar .z forwardCount))),
      .assign (.shotPos .y) (.narrow 16 (plus (r (.shotPos .z)) (sar .y count))),
      .assign .hit (n 1)]) noop]

-- 67f3 normalizes downward only, then clips the explosion center. The caller
-- supplies the age after the original routine's initial increment.
def explosionView : Stmt := Id.run do
  let middle (a : Axis) : N := .narrow 32 (.shift 16 (r (.relative a)))
  let outside (a : Axis) : Expr .condition :=
    .or (.lt (middle a) (n (-16385))) (.not (.lt (middle a) (n 16385)))
  return .sequence [
    relativeTo Field.targetPos Field.pos, .assign .range (n 0),
    .repeat 64 (.branch (any (axes.map outside))
      (.sequence (axes.map (fun a => .assign (.relative a) (.shift 1 (r (.relative a)))) ++
        [.assign .range (minus (r .range) (n 1))])) noop),
    .sequence (axes.map (fun a => .assign (.shotPos a) (.narrow 16 (.shift 16 (r (.relative a)))))),
    .assign (temp 1) (directionDot .right), .assign (temp 2) (directionDot .up),
    .assign (temp 3) (directionDot .forward), .assign .hit (n 0),
    .assign (temp 4) (.quot (r (temp 1)) (n 2)),
    .assign (temp 5) (.quot (r (temp 2)) (n 2)),
    .assign (.shotVel .x) (.choose (negative (r .range)) (times (r .targetActive) (n 2))
      (times (r .targetActive) (n 4))),
    .branch (all [positive (r (temp 3)), .not (.lt (r .range) (n (-1))),
      .not (.lt (r (temp 3)) (r (temp 4))),
      .not (.lt (r (temp 4)) (.narrow 16 (neg (r (temp 3))))),
      .not (.lt (r (temp 3)) (r (temp 5))),
      .not (.lt (r (temp 5)) (.narrow 16 (neg (r (temp 3))))),
      .not (.lt (n 1024) (r (.shotVel .x)))]) (.assign .hit (n 1)) noop]

-- A single particle from the user-supplied original direction table. Age,
-- count and index are separately managed by the scene; no asset is embedded.
def explosionFragment : Stmt := .sequence [
  .assign .hit (n 0),
  .branch (.not (.lt (minus (n 64) (r .targetPhase)) (r .targetActive))) (.sequence [
    .sequence (axes.map (fun a => .assign (.relative a) (times (n 65536)
      (.narrow 16 (plus (r (.targetPos a)) (times (r (.starDirection a)) (r .health))))))),
    .assign (temp 1) (directionDot .right), .assign (temp 2) (directionDot .up),
    .assign (temp 3) (directionDot .forward),
    .branch (.lt (n 512) (r (temp 3))) (.sequence [
      .assign .hit (n 1),
      .assign .ammo (.choose (.eq (.low 1 (r .targetPhase)) (n 0)) (n 14) (n 12)),
      .assign (.shotPos .x) (.narrow 16 (.quot (times (r (temp 1)) (n 512)) (r (temp 3)))),
      .assign (.shotPos .y) (.narrow 16 (.quot (times (r (temp 2)) (n 384)) (r (temp 3)))),
      .assign (.shotVel .x) (.choose (negative (r .range))
        (.choose (negative (.narrow 16 (times (r (temp 3)) (n 2)))) (n (-1)) (n 0))
        (.narrow 16 (times (r (temp 3)) (n 2)))),
      .assign (.shotVel .y) (.narrow 16 (.quot (times
        (.choose (negative (r .range)) (n 8) (n 16)) (n 512)) (r (temp 3))))]) noop]) noop]

end NetWarsIR.Spatial
