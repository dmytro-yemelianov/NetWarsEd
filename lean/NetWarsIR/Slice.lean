import NetWarsIR.IR

namespace NetWarsIR

private def spawn : Stmt 1 :=
  let i : Index 1 := .bound 0
  .branch (.and (.not (.read (.projAlive i))) (.zero (.read .cooldown)))
    (block [
      .assign (.projAlive i) (.bool true),
      .assign (.projX i) (.read .x), .assign (.projY i) (.read .y),
      .assign (.projVx i) (.add (.read .vx) (.fixedMul (.int 524288) (.cos (.read .heading)))),
      .assign (.projVy i) (.add (.read .vy) (.fixedMul (.int 524288) (.sin (.read .heading)))),
      .assign (.ttl i) (.word 150),
      .assign .cooldown (.word 10),
      .emit (.spawned i)]) .skip

private def flight : Stmt 1 :=
  let i : Index 1 := .bound 0
  .branch (.read (.projAlive i))
    (block [
      .assign (.projX i) (.add (.read (.projX i)) (.read (.projVx i))),
      .assign (.projY i) (.add (.read (.projY i)) (.read (.projVy i))),
      .assign (.ttl i) (.dec (.read (.ttl i))),
      .branch (.zero (.read (.ttl i)))
        (block [.assign (.projAlive i) (.bool false), .emit (.expired i)]) .skip]) .skip

-- This AST, rather than a handwritten Rust step, is the source of the slice rules.
def slice : Stmt 0 := block [
  .require (.and (.le (.int (-2048)) .turn) (.le .turn (.int 2048))) .invalidTurn,
  .require (.and (.le (.int 0) .thrust) (.le .thrust (.int 1024))) .invalidThrust,
  .branch (.read .alive) (block [
    .assign .heading (.rotate (.read .heading) .turn),
    .assign .vx (.add (.read .vx) (.fixedMul (.mul .thrust (.int 64)) (.cos (.read .heading)))),
    .assign .vy (.add (.read .vy) (.fixedMul (.mul .thrust (.int 64)) (.sin (.read .heading)))),
    .assign .x (.add (.read .x) (.read .vx)),
    .assign .y (.add (.read .y) (.read .vy)),
    .assign .cooldown (.dec (.read .cooldown)),
    .branch .fire
      (.branch (.zero (.read .cooldown))
        (block [.forProjectiles spawn,
          .branch (.zero (.read .cooldown)) (.emit .noCapacity) .skip])
        (.emit .cooldown)) .skip]) .skip,
  .forProjectiles flight,
  .assign .tick (.nextTick (.read .tick))]

end NetWarsIR
