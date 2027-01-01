//! The tutorials (`docs/user/en/tutorials`), one shot each and a picture per step. Every mesh
//! grows as its text says, and passes the check at the end.

mod aerofoil;
mod backward_step;
mod cylinder;
mod nozzle;
mod pipe;
mod projection;
mod repair;
mod turbine;

use super::super::Shot;

/// The tutorials' shots, in the order of their pages.
pub(super) fn all() -> Vec<Shot> {
    let shot = |name, steps| Shot { name, steps };
    vec![
        shot("tutorial-backward-step", backward_step::steps()),
        shot("tutorial-pipe", pipe::steps()),
        shot("tutorial-cylinder", cylinder::steps()),
        shot("tutorial-aerofoil", aerofoil::steps()),
        shot("tutorial-nozzle", nozzle::steps()),
        shot("tutorial-repair", repair::steps()),
        shot("tutorial-projection", projection::steps()),
        shot("tutorial-turbine", turbine::steps()),
    ]
}
