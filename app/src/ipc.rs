//! Tek örnek denetimi ve örnekler arası dosya yolu iletimi.
//!
//! İlk örnek 127.0.0.1 üzerinde sabit bir yerel portu dinler. Sonraki örnekler
//! bağlanamayınca (port dolu) dosya yolunu bu bağlantı üzerinden ilk örneğe
//! gönderip çıkar; böylece yeni pencere açılmaz, dosya mevcut pencerede açılır.

use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::mpsc::Sender;
use std::time::Duration;

const ADDR: &str = "127.0.0.1:47621";

/// Yalnızca pencereyi öne getirme isteği (dosya yolu yoksa gönderilir).
pub const FOCUS_REQUEST: &str = "\u{0}focus";

pub enum Instance {
    Primary(TcpListener),
    Secondary,
    /// Port başka bir süreç tarafından kullanılıyor ve bağlantı kurulamadı:
    /// tek örnek denetimi olmadan normal şekilde açılır.
    Unavailable,
}

fn addr() -> SocketAddr {
    ADDR.parse().expect("geçerli yerel adres")
}

pub fn acquire() -> Instance {
    match TcpListener::bind(addr()) {
        Ok(listener) => Instance::Primary(listener),
        Err(_) => match TcpStream::connect_timeout(&addr(), Duration::from_millis(500)) {
            Ok(_) => Instance::Secondary,
            Err(_) => Instance::Unavailable,
        },
    }
}

/// İkincil örnekten ilk örneğe dosya yolunu (veya odak isteğini) gönderir.
pub fn forward(path: Option<&Path>) {
    if let Ok(mut stream) = TcpStream::connect_timeout(&addr(), Duration::from_millis(800)) {
        let line = match path {
            Some(p) => p.to_string_lossy().into_owned(),
            None => FOCUS_REQUEST.to_string(),
        };
        let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
        let _ = writeln!(stream, "{}", line);
        let _ = stream.flush();
    }
}

/// Ana örneğin dinleyicisini arka plan iş parçacığında çalıştırır; gelen yolları
/// kanala yazar.
pub fn spawn_listener(listener: TcpListener, tx: Sender<String>) {
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let reader = BufReader::new(stream);
                for line in reader.lines().map_while(Result::ok) {
                    let line = line.trim().to_string();
                    if !line.is_empty() {
                        let _ = tx.send(line);
                    }
                }
            });
        }
    });
}
