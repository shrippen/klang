//! Receives the station the core asks for: its bytes go straight into the engine's stream,
//! its titles and state into the core, each under the connection's take.

use crossbeam_channel::Sender;
use klang_engine::Stream;
use klang_live::{Reach, Sink, State, Station, Tuner};
use klang_navidrome::InternetRadio;

use crate::core::{Input, News, RadioOrigin};
use crate::library::Library;

/// What receives a station; dropping it stops.
pub(crate) enum Reception {
    // Held for its drop.
    Network {
        _tuner: Tuner,
    },
    #[cfg(feature = "demo")]
    Demo {
        _broadcast: crate::demo::Broadcast,
    },
}

struct Feed {
    take: u64,
    stream: Stream,
    facts: Sender<Input>,
}

impl Feed {
    fn tell(&self, news: News) {
        // Fails only once the player ends.
        let _ = self.facts.send(Input::OnAir {
            take: self.take,
            news,
        });
    }
}

/// Never waits: the receiving thread calls it, and whoever stops it waits for the call.
impl Sink for Feed {
    fn connected(&mut self, station: &Station) {
        self.stream.connect(&station.content_type);
    }

    fn audio(&mut self, bytes: &[u8]) {
        self.stream.push(bytes);
    }

    fn title(&mut self, title: &str) {
        self.tell(News::Title(title.to_string()));
    }

    fn state(&mut self, state: State) {
        self.tell(News::State(state));
    }
}

/// Returns at once. The demo's stations are made up: nothing is asked over the network.
pub(crate) fn tune(
    library: &Library,
    radio: &InternetRadio,
    origin: &RadioOrigin,
    take: u64,
    stream: Stream,
    facts: Sender<Input>,
) -> Reception {
    let feed = Feed {
        take,
        stream,
        facts,
    };
    #[cfg(feature = "demo")]
    if crate::demo::is_station(&radio.stream_url) {
        return Reception::Demo {
            _broadcast: crate::demo::Broadcast::start(library.clone(), &radio.id, feed),
        };
    }
    #[cfg(not(feature = "demo"))]
    let _ = library;

    // Anyone can enter a station in the list: its address may not lead into the own network.
    let reach = match origin {
        RadioOrigin::Server => Reach::Anywhere,
        RadioOrigin::Listed { .. } => Reach::Outside,
    };
    Reception::Network {
        _tuner: klang_live::tune(&radio.stream_url, reach, feed),
    }
}
