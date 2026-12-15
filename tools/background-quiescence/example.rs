//! Synthetic demonstration; not part of the game or Android service.
use turn_gate::Gate;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Errors are deliberately printed as debug values in this standalone example.
    run().map_err(|e| format!("gate error: {e:?}").into())
}

fn run() -> Result<(), turn_gate::Error> {
    let gate = Gate::default();
    let ticket = gate.open(1)?; // a synthetic session, never a player account
    let turn = gate.begin(&ticket)?;
    assert!(!gate.revoke(&ticket)?); // close admission, turn is still alive
    assert!(!gate.quiescent()?);
    drop(turn); // actual work must finish before this drop
    assert!(gate.quiescent()?);
    println!("synthetic turn drained after revocation");
    Ok(())
}
