import NetWarsIR.Spatial
import NetWarsIR.StarTable

namespace NetWarsIR.Spatial

private def starDot (b : Basis) : N := .narrow 16 (.shift 14 (.narrow 32
  (sum (axes.map fun a => times (r (.basis b a)) (r (.starDirection a))))))

-- DOS 46a3: project a static direction only when forward dot exceeds 11999.
def starProjection : Stmt := .sequence [
  .assign .hit (n 0),
  .assign (temp 0) (starDot .forward),
  .branch (.lt (n 11999) (r (temp 0))) (.sequence [
    .assign (temp 1) (starDot .right), .assign (temp 2) (starDot .up),
    .assign (.shotPos .x) (.narrow 16 (.quot (times (r (temp 1)) (n 512)) (r (temp 0)))),
    .assign (.shotPos .y) (.narrow 16 (.quot (times (r (temp 2)) (n 384)) (r (temp 0)))),
    .assign .hit (n 1)]) noop]

-- DOS 0b1f: screen coordinates are signed words; SUB wraps before the
-- signed 32-bit determinant. A zero determinant is retained.
def faceWinding : Stmt :=
  let dx01 := .narrow 16 (.sub (r (.targetPos .x)) (r (.targetPos .y)))
  let dx02 := .narrow 16 (.sub (r (.targetPos .x)) (r (.targetPos .z)))
  let dy01 := .narrow 16 (.sub (r (.observerPos .x)) (r (.observerPos .y)))
  let dy02 := .narrow 16 (.sub (r (.observerPos .x)) (r (.observerPos .z)))
  let determinant := .narrow 32 (.sub (times dx01 dy02) (times dx02 dy01))
  .branch (.lt determinant (n 0)) (.assign .hit (n 0)) (.assign .hit (n 1))

end NetWarsIR.Spatial
