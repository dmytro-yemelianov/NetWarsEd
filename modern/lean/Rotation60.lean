import NetWarsIR.Missile

/- Compile the original typed pitch/yaw IR into a callable rotation primitive.
   The high-frequency controller supplies an angle for this update; unlike the
   original complete controller, this primitive does not ramp the input rate. -/
namespace NetWarsModern.Rotation60
open NetWarsIR.Spatial

private def axis : Axis → String
  | .x => "x" | .y => "y" | .z => "z"
private def basis : Basis → String
  | .forward => "forward" | .right => "right" | .up => "up"
private def field : Field → String
  | .basis b a => s!"next.basis.{basis b}.{axis a}"
  | .pos a => s!"next.pos.{axis a}"
  | .observerPos a => s!"observer_pos.{axis a}"
  | .relative a => s!"relative.{axis a}"
  | .range => "normal_shift"
  | .modelExponent => "model_exponent"
  | .visualScale => "next.visual_scale"
  | .pitch => "next.pitch_rate"
  | .yaw => "next.yaw_rate"
  | .roll => "next.roll_rate"
  | .temporary i => s!"tmp[{i.val}]"
  | _ => "compile_error!(\"unsupported rotation field\")"

private def expr : Expr t → String
  | .boolean b => toString b
  | .literal n => s!"({n}i128)"
  | .read p => s!"({field p} as i128)"
  | .key _ => "compile_error!(\"unexpected key in rotation\")"
  | .add a b => s!"({expr a} + {expr b})"
  | .sub a b => s!"({expr a} - {expr b})"
  | .mul a b => s!"({expr a} * {expr b})"
  | .quot a b => s!"({expr a} / {expr b})"
  | .shift n a => s!"({expr a} >> {n})"
  | .low n a => s!"({expr a} & {(2 ^ n : Nat) - 1}i128)"
  | .narrow n a => s!"({expr a} as i{n} as i128)"
  | .sin a => s!"(SINE[({expr a} & 2047) as usize] as i128)"
  | .scale _ _ => "compile_error!(\"unexpected scale in rotation\")"
  | .eq a b => s!"({expr a} == {expr b})"
  | .lt a b => s!"({expr a} < {expr b})"
  | .or a b => s!"({expr a} || {expr b})"
  | .and a b => s!"({expr a} && {expr b})"
  | .not (.eq a b) => s!"({expr a} != {expr b})"
  | .not (.lt a b) => s!"({expr a} >= {expr b})"
  | .not a => s!"!({expr a})"
  | .choose c a b => s!"(if {expr c} \{ {expr a} } else \{ {expr b} })"

private def spaces (n : Nat) := String.ofList (List.replicate n ' ')
private def stmt (indent : Nat) : Stmt → String
  | .assign p (.narrow bits e) =>
    if bits == p.bits then
      s!"{spaces indent}{field p} = ({expr e}) as i{p.bits};\n"
    else
      s!"{spaces indent}{field p} = (({expr e}) as i{bits}) as i{p.bits};\n"
  | .assign p e => s!"{spaces indent}{field p} = ({expr e}) as i{p.bits};\n"
  | .sequence statements => String.join (statements.map (stmt indent))
  | .branch c yes (.sequence []) =>
    s!"{spaces indent}if {expr c} \{\n{stmt (indent + 4) yes}{spaces indent}}\n"
  | .branch c (.sequence []) no =>
    s!"{spaces indent}if {expr (.not c)} \{\n{stmt (indent + 4) no}{spaces indent}}\n"
  | .branch c yes no =>
    s!"{spaces indent}if {expr c} \{\n{stmt (indent + 4) yes}{spaces indent}} else \{\n" ++
    stmt (indent + 4) no ++ s!"{spaces indent}}\n"
  | .repeat count body =>
    s!"{spaces indent}for _ in 0..{count} \{\n{stmt (indent + 4) body}{spaces indent}}\n"

def emit : String :=
  "// GENERATED from the original typed flightPitch/flightYaw Lean IR; do not edit.\n" ++
  "#![allow(unused_parens, clippy::double_parens, clippy::unnecessary_cast, clippy::collapsible_else_if, clippy::nonminimal_bool)]\n" ++
  "use netwars_spatial::{Basis, Flight, Missile, Vec3, SINE};\n" ++
  "pub fn rotate_basis(basis: Basis, pitch: i16, yaw: i16) -> Basis {\n" ++
  "    let mut next = Flight { basis, pitch_rate: pitch, yaw_rate: yaw, ..Flight::default() };\n" ++
  "    let mut tmp = [0i64; 6];\n" ++
  stmt 4 flightPitch ++ stmt 4 flightYaw ++
  "    next.basis\n}\n\n" ++
  "pub fn rotate_basis_3axis(basis: Basis, pitch: i16, roll: i16, yaw: i16) -> Basis {\n" ++
  "    let mut next = Missile { basis, pitch_rate: pitch, roll_rate: roll, yaw_rate: yaw, ..Missile::default() };\n" ++
  "    let mut tmp = [0i64; 6];\n" ++
  stmt 4 flightPitch ++
  stmt 4 (.branch (zero (r .roll)) noop (.sequence [rotate .right .up .roll, cross .forward .right .up])) ++
  stmt 4 flightYaw ++
  "    next.basis\n}\n\n" ++
  "pub fn visual_range(position: Vec3, observer_pos: Vec3, model_exponent: i16) -> i16 {\n" ++
  "    let mut next = Missile { pos: position, ..Missile::default() };\n" ++
  "    let mut relative = Vec3::default();\n" ++
  "    let mut normal_shift: i16;\n" ++
  stmt 4 visualRange ++
  "    next.visual_scale\n}\n"

end NetWarsModern.Rotation60

def main : IO Unit := do
  let stdout ← IO.getStdout
  stdout.putStr NetWarsModern.Rotation60.emit
