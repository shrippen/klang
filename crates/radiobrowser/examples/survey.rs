//! Arranges a saved list (the JSON of `/json/stations`) and says what came of it, without a
//! network: for judging the preparation.
//!
//!   cargo run --release -p klang-radiobrowser --example survey -- <list.json> [places.tsv]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::Instant;

use klang_radiobrowser::{Client, Directory, Kind};

/// Hands the saved file to the client from a local port, the way a server would.
fn serve(body: Vec<u8>) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("a port").port();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("a client");
        let mut request = [0; 4096];
        let _ = stream.read(&mut request);
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(head.as_bytes());
        let _ = stream.write_all(&body);
    });

    port
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let body = std::fs::read(args.first().expect("a saved list")).expect("the list");
    let port = serve(body);

    let start = Instant::now();
    let records = Client::at(&format!("http://127.0.0.1:{port}"))
        .fetch(&|| true)
        .expect("a list");
    let read = start.elapsed();
    let start = Instant::now();
    let count = records.len();
    let directory = Directory::arrange(records);
    let arranged = start.elapsed();

    let mut out = std::io::stdout().lock();
    writeln!(
        out,
        "records {count}, read in {read:.1?}, arranged in {arranged:.1?}"
    )
    .expect("out");
    writeln!(out, "stations {}", directory.stations.len()).expect("out");
    for kind in [
        Kind::Town,
        Kind::Near,
        Kind::Country,
        Kind::State,
        Kind::Region,
    ] {
        let places = directory.places.iter().filter(|p| p.kind == kind);
        let (n, held) = places.fold((0, 0), |(n, held), p| (n + 1, held + p.stations.len()));
        writeln!(out, "{kind:?}: {n} places, {held} stations").expect("out");
    }

    // One station a line: name, country, kind, town, latitude, longitude, popularity.
    let Some(to) = args.get(1) else { return };
    let mut table = String::new();
    for s in &directory.stations {
        let p = &directory.places[s.place];
        table += &format!(
            "{}\t{}\t{:?}\t{}\t{}\t{}\t{}\n",
            s.name, s.country, p.kind, p.name, p.lat, p.lon, s.popularity
        );
    }
    std::fs::write(to, table).expect("the table");
}
