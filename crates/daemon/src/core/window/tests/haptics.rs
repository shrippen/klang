//! Haptics rest while no window is there to stop them.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use klang_wire::What;
use serde_json::{Value, json};

use super::{poll_until, scratch};
use crate::core::{Core, Scratch};

/// Longer than the device needs for its next command.
const A_WHILE: Duration = Duration::from_secs(3);
const HEAD_END: &[u8] = b"\r\n\r\n";
const UPGRADE: &[u8] = b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n\r\n";
/// A final text frame; the length's marker for two bytes more.
const TEXT: u8 = 0x81;
const TWO_BYTES: u8 = 126;

/// What the device was told.
#[derive(Debug, PartialEq)]
enum Told {
    Move,
    Stop,
}

/// An Intiface Central with one vibrator, for one client: its address, and what it is told.
fn intiface() -> (String, Receiver<Told>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    let (tell, told) = channel();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        upgrade(&mut stream);
        while let Some((kind, body)) = message(&mut stream) {
            match kind.as_str() {
                "RequestServerInfo" => answer(
                    &mut stream,
                    json!([{"ServerInfo": {"Id": 1, "MessageVersion": 3, "MaxPingTime": 0}}]),
                ),
                "RequestDeviceList" => answer(&mut stream, devices()),
                "StopAllDevices" => drop(tell.send(Told::Stop)),
                "ScalarCmd" if body["Scalars"][0]["Scalar"].as_f64() > Some(0.0) => {
                    drop(tell.send(Told::Move));
                }
                _ => {}
            }
        }
    });
    (url, told)
}

fn devices() -> Value {
    let motor = json!({"ActuatorType": "Vibrate", "FeatureDescriptor": "Motor", "StepCount": 100});
    json!([{"DeviceList": {"Id": 3, "Devices": [{
        "DeviceIndex": 0,
        "DeviceName": "Simulated",
        "DeviceMessageTimingGap": 100,
        "DeviceMessages": {"ScalarCmd": [motor], "StopDeviceCmd": {}},
    }]}}])
}

fn upgrade(stream: &mut TcpStream) {
    let mut head = Vec::new();
    while !head.ends_with(HEAD_END) {
        let mut byte = [0];
        stream.read_exact(&mut byte).unwrap();
        head.extend(byte);
    }
    stream.write_all(UPGRADE).unwrap();
}

/// The next message, a short masked text frame; None at the end of the stream.
fn message(stream: &mut TcpStream) -> Option<(String, Value)> {
    let mut head = [0; 2];
    stream.read_exact(&mut head).ok()?;
    let mut length = usize::from(head[1] & 0x7f);
    if length == usize::from(TWO_BYTES) {
        let mut long = [0; 2];
        stream.read_exact(&mut long).ok()?;
        length = u16::from_be_bytes(long).into();
    }
    let mut mask = [0; 4];
    stream.read_exact(&mut mask).ok()?;
    let mut text = vec![0; length];
    stream.read_exact(&mut text).ok()?;
    let keys = mask.iter().cycle();
    text.iter_mut()
        .zip(keys)
        .for_each(|(byte, key)| *byte ^= key);
    let packet: Value = serde_json::from_slice(&text).ok()?;
    let (kind, body) = packet[0].as_object()?.iter().next()?;
    Some((kind.clone(), body.clone()))
}

fn answer(stream: &mut TcpStream, packet: Value) {
    let text = packet.to_string();
    let mut frame = vec![TEXT, TWO_BYTES];
    frame.extend(u16::try_from(text.len()).unwrap().to_be_bytes());
    frame.extend(text.as_bytes());
    stream.write_all(&frame).unwrap();
}

/// Polls until the device is told `wanted`.
fn hear(core: &mut Core, told: &Receiver<Told>, wanted: &Told) {
    poll_until(core, |_, _| told.try_iter().any(|what| what == *wanted));
}

/// The owner's word: haptics pause without a window, and go on with the next one. The music
/// plays on all the while.
#[test]
fn the_device_rests_without_a_window() {
    let (url, told) = intiface();
    let (mut core, dir) = scratch("haptics", Scratch::Demo);
    let mut settings = core.settings.get();
    settings.haptik.url = url;
    core.settings.set(settings);
    core.window_came();
    core.start();
    core.radio(What::Album, "harbour-lights");
    hear(&mut core, &told, &Told::Move);

    core.window_left();
    let left = Instant::now();
    let mut stopped = false;
    let mut moved = false;
    while left.elapsed() < A_WHILE {
        core.poll();
        for what in told.try_iter() {
            moved = stopped && what == Told::Move;
            stopped |= what == Told::Stop;
        }
        assert!(!moved, "the device moves without a window");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(stopped, "the device was not stopped");

    // A media key resumes the music, not the device.
    core.with_player(|player| {
        player.pause();
        player.resume();
    });
    let resumed = Instant::now();
    while resumed.elapsed() < A_WHILE {
        core.poll();
        assert!(!told.try_iter().any(|what| what == Told::Move), "resumed");
        std::thread::sleep(Duration::from_millis(10));
    }

    core.window_came();
    hear(&mut core, &told, &Told::Move);
    let _ = std::fs::remove_dir_all(dir);
}
