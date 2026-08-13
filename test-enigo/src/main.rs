use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use std::thread;
use std::time::Duration;

fn main() {
    env_logger::init();
    println!("Inizializzazione di enigo in corso...");
    let enigo_result = Enigo::new(&Settings::default());
    
    match enigo_result {
        Ok(mut enigo) => {
            println!("Enigo inizializzato con successo!");
            println!("Hai 4 secondi per cliccare su un editor di testo o un'altra finestra...");
            thread::sleep(Duration::from_secs(4));
            
            println!("1. Test di digitazione diretta...");
            if let Err(e) = enigo.text("Questo testo è digitato direttamente da Enigo!\n") {
                eprintln!("Errore durante la digitazione diretta: {:?}", e);
            }
            
            thread::sleep(Duration::from_millis(500));
            
            println!("2. Test della scorciatoia Incolla (Ctrl+V)...");
            if let Err(e) = enigo.key(Key::Control, Direction::Press) {
                eprintln!("Errore Ctrl Press: {:?}", e);
            }
            if let Err(e) = enigo.key(Key::Unicode('v'), Direction::Click) {
                eprintln!("Errore V Click: {:?}", e);
            }
            if let Err(e) = enigo.key(Key::Control, Direction::Release) {
                eprintln!("Errore Ctrl Release: {:?}", e);
            }
            
            println!("Test completato.");
        }
        Err(e) => {
            eprintln!("FATAL: Impossibile inizializzare enigo: {:?}", e);
        }
    }
}
