//! What a load brought, ready to tell: one constructor per kind of load, built in the
//! background. Each names all the core needs, the hearts and stars too.

use klang_player::history::Heard;
use klang_player::{
    Album, Diary, FineWave, Genre, Headphone, History, Hits, InternetRadio, Listed, LookBack,
    Lyrics, OutputDevice, Playlist, RadioDirectory, RadioFound, RadioPlace, RadioStation, Reason,
    RulesPage, Song, SongBeats, Sound, Station,
};
use klang_wire::{Found, Page, Property};
use serde_json::{Value, json};

use super::marks::Said;
use super::way::Way;
use super::{Outcome, Update, tell};
use crate::lang::Lang;
use crate::views::{self, ArtistPage};

/// The reason of a load that needs the person's yes to Radio Browser; QML tells it apart.
const NO_CONSENT: &str = "no-consent";

/// A load that finished in the background: what it brought, or why not.
pub(super) type Loaded = Result<Brought, String>;

pub(super) struct Brought {
    /// Where the window shows it, and what; none: it only reports how it ended.
    pub(super) told: Option<Update>,
    pub(super) outcome: Outcome,
    /// Songs to remember, so that they can be played by id.
    pub(super) songs: Vec<Song>,
    /// Hearts and stars the server said with it.
    pub(super) said: Vec<Said>,
    pub(super) then: Then,
}

/// What the core does with a load besides telling it.
pub(super) enum Then {
    Nothing,
    KeepSounds(Vec<Sound>),
    StartRadio(Vec<Song>),
    /// A playlist's songs, smoothed: their ids in the order to play.
    PlayOrder(Vec<String>),
    Tune(Station, Vec<Song>),
    TuneLive(InternetRadio),
    LiveBack(InternetRadio),
    /// A station of the list, at the place with this id.
    TuneListed(Box<RadioStation>, String),
    ListedBack(Box<RadioStation>, String),
    /// The kept stations are told as they stand now, not as when the load ran.
    TellKept,
}

impl Brought {
    pub(super) fn catalog(sounds: Vec<Sound>) -> Brought {
        let json = Value::from(sounds.iter().map(views::sound).collect::<Vec<_>>());
        Brought {
            told: told(Property::Library(Found::Catalog), json),
            outcome: filled(sounds.len()),
            songs: sounds.iter().map(|sound| sound.song.clone()).collect(),
            // None: the catalog holds the songs as klang remembers them.
            said: Vec::new(),
            then: Then::KeepSounds(sounds),
        }
    }

    pub(super) fn shelf(shelf: Vec<(Album, Vec<Song>)>) -> Brought {
        let json = shelf
            .iter()
            .map(|(album, songs)| views::album(album, songs))
            .collect::<Vec<_>>();
        let said = shelf.iter().flat_map(|(album, tracks)| {
            std::iter::once(Said::from(album)).chain(tracks.iter().map(Said::from))
        });
        Brought {
            told: told(Property::Library(Found::Shelf), Value::from(json)),
            outcome: filled(shelf.len()),
            said: said.collect(),
            songs: shelf.into_iter().flat_map(|(_, songs)| songs).collect(),
            then: Then::Nothing,
        }
    }

    pub(super) fn history(history: History<Heard>) -> Brought {
        let found = history
            .rows
            .iter()
            .filter_map(|row| row.album.as_ref().ok());
        Brought {
            told: told(Property::Library(Found::History), views::history(&history)),
            outcome: filled(history.rows.len()),
            songs: found.flat_map(|found| found.tracks.clone()).collect(),
            // None: the history's modes show no hearts.
            said: Vec::new(),
            then: Then::Nothing,
        }
    }

    /// What was heard in a span; empty without an hour in it.
    pub(super) fn heard(back: LookBack) -> Brought {
        let named = || back.songs.iter().map(|heard| &heard.song);
        Brought {
            told: told(Property::Page(Page::Heard), views::look_back(&back)),
            outcome: filled(back.hours.len()),
            said: named().map(Said::from).collect(),
            songs: named().cloned().collect(),
            then: Then::Nothing,
        }
    }

    /// One entry per earlier year with an album heard on this day; empty without one.
    /// `partial`: asking again later may bring more.
    pub(super) fn on_day((days, partial): (Vec<LookBack>, bool)) -> Brought {
        let entries: Vec<Value> = days.iter().map(views::look_back).collect();
        let json = json!({"days": entries, "partial": partial});
        Brought {
            told: told(Property::Page(Page::OnDay), json),
            outcome: filled(days.len()),
            // Albums only: no song to remember or to show a heart for.
            said: Vec::new(),
            songs: Vec::new(),
            then: Then::Nothing,
        }
    }

    /// Day by day; empty without a day that had a play.
    pub(super) fn diary(diary: Diary) -> Brought {
        let songs: Vec<Song> = diary
            .days
            .iter()
            .flat_map(|day| &day.runs)
            .flat_map(|run| &run.songs)
            .map(|heard| heard.song.clone())
            .collect();
        Brought {
            told: told(Property::Page(Page::Diary), views::diary(&diary)),
            outcome: filled(diary.days.len()),
            said: songs.iter().map(Said::from).collect(),
            songs,
            then: Then::Nothing,
        }
    }

    pub(super) fn described(songs: Vec<Song>) -> Brought {
        let json = Value::from(songs.iter().map(views::song).collect::<Vec<_>>());
        Brought {
            told: told(Property::Library(Found::Described), json),
            outcome: filled(songs.len()),
            said: songs.iter().map(Said::from).collect(),
            songs,
            then: Then::Nothing,
        }
    }

    pub(super) fn found(hits: Hits) -> Brought {
        let songs = hits.songs.iter().map(Said::from);
        let albums = hits.albums.iter().map(Said::from);
        let artists = hits.artists.iter().map(Said::from);
        Brought {
            told: told(Property::Library(Found::Found), views::hits(&hits)),
            outcome: filled(hits.songs.len() + hits.albums.len() + hits.artists.len()),
            said: songs.chain(albums).chain(artists).collect(),
            songs: hits.songs,
            then: Then::Nothing,
        }
    }

    pub(super) fn albums(list: Vec<Album>) -> Brought {
        Brought::album_list(Property::Library(Found::Albums), list)
    }

    /// The albums put aside to hear later, newest first.
    pub(super) fn later(list: Vec<Album>) -> Brought {
        Brought::album_list(Property::Page(Page::Later), list)
    }

    /// Often played albums not played for long.
    pub(super) fn unheard(list: Vec<Album>) -> Brought {
        Brought::album_list(Property::Page(Page::Unheard), list)
    }

    fn album_list(property: Property, list: Vec<Album>) -> Brought {
        Brought {
            told: told(property, views::albums(&list)),
            outcome: filled(list.len()),
            songs: Vec::new(),
            said: list.iter().map(Said::from).collect(),
            then: Then::Nothing,
        }
    }

    pub(super) fn outputs(outputs: Vec<OutputDevice>) -> Brought {
        #[allow(unused_mut)]
        let mut listed = views::outputs(&outputs);
        #[cfg(feature = "demo")]
        crate::demo_speaker::list(&mut listed, crate::demo_speaker::name().as_deref());

        Brought {
            told: told(Property::Page(Page::Outputs), listed),
            outcome: filled(outputs.len()),
            songs: Vec::new(),
            said: Vec::new(),
            then: Then::Nothing,
        }
    }

    pub(super) fn genres(genres: Vec<Genre>) -> Brought {
        Brought {
            told: told(Property::Library(Found::Genres), views::genres(&genres)),
            outcome: filled(genres.len()),
            songs: Vec::new(),
            said: Vec::new(),
            then: Then::Nothing,
        }
    }

    pub(super) fn artist(page: ArtistPage) -> Brought {
        let artist = std::iter::once(Said::from(&page.artist));
        let albums = page.albums.iter().map(Said::from);
        let top = page.top.iter().map(Said::from);
        let similar = page.info.similar.iter().map(Said::from);
        Brought {
            told: told(Property::Library(Found::Artist), views::artist_page(&page)),
            outcome: filled(page.shown()),
            songs: Vec::new(),
            said: artist.chain(albums).chain(top).chain(similar).collect(),
            then: Then::Nothing,
        }
    }

    /// The way from one song to another; no songs: there is none.
    pub(super) fn way(way: Way) -> Brought {
        let (songs, same) = match way {
            Way::Songs(songs) => (songs, false),
            Way::Same => (Vec::new(), true),
        };
        let listed: Vec<Value> = songs.iter().map(views::song).collect();
        let json = serde_json::json!({ "songs": listed, "same": same });
        Brought {
            told: told(Property::Library(Found::Way), json),
            outcome: filled(songs.len()),
            said: songs.iter().map(Said::from).collect(),
            songs,
            then: Then::Nothing,
        }
    }

    pub(super) fn playlists(lists: Vec<Playlist>) -> Brought {
        Brought {
            told: told(Property::Page(Page::Playlists), views::playlists(&lists)),
            outcome: filled(lists.len()),
            songs: Vec::new(),
            said: Vec::new(),
            then: Then::Nothing,
        }
    }

    pub(super) fn playlist((list, songs): (Playlist, Vec<Song>)) -> Brought {
        Brought {
            told: told(
                Property::Page(Page::Playlist),
                views::playlist_page(&list, &songs),
            ),
            outcome: filled(songs.len()),
            said: songs.iter().map(Said::from).collect(),
            songs,
            then: Then::Nothing,
        }
    }

    /// What the editor of rules opens; `id` "" for a playlist to be made.
    pub(super) fn rules(id: &str, page: &RulesPage) -> Brought {
        Brought {
            told: told(Property::Page(Page::Rules), views::rules(id, page)),
            outcome: Outcome::Ok,
            songs: Vec::new(),
            said: Vec::new(),
            then: Then::Nothing,
        }
    }

    pub(super) fn picks(picks: Vec<(Reason, Album)>) -> Brought {
        Brought {
            told: told(Property::Page(Page::Picks), views::picks(&picks)),
            outcome: filled(picks.len()),
            songs: Vec::new(),
            said: picks.iter().map(|(_, album)| Said::from(album)).collect(),
            then: Then::Nothing,
        }
    }

    /// The albums heard last and those added last.
    pub(super) fn lately((heard, added): (Vec<Album>, Vec<Album>)) -> Brought {
        Brought {
            told: told(Property::Page(Page::Lately), views::lately(&heard, &added)),
            outcome: filled(heard.len() + added.len()),
            songs: Vec::new(),
            said: heard.iter().chain(&added).map(Said::from).collect(),
            then: Then::Nothing,
        }
    }

    /// Of which song, and its words.
    pub(super) fn lyrics((id, lyrics): (String, Lyrics)) -> Brought {
        Brought {
            told: told(Property::Page(Page::Lyrics), views::lyrics(&id, &lyrics)),
            outcome: filled(lyrics.lines.len()),
            songs: Vec::new(),
            said: Vec::new(),
            then: Then::Nothing,
        }
    }

    /// Of which album, and the notes on it.
    pub(super) fn album_notes((id, notes): (String, String)) -> Brought {
        Brought {
            told: told(
                Property::Page(Page::AlbumNotes),
                views::album_notes(&id, &notes),
            ),
            outcome: filled(usize::from(!notes.is_empty())),
            songs: Vec::new(),
            said: Vec::new(),
            then: Then::Nothing,
        }
    }

    /// Of which song, and its loudness over time.
    pub(super) fn wave((id, points): (String, Vec<f32>)) -> Brought {
        Brought {
            told: told(Property::Page(Page::Wave), views::wave(&id, &points)),
            outcome: filled(points.len()),
            songs: Vec::new(),
            said: Vec::new(),
            then: Then::Nothing,
        }
    }

    /// Of which song, and its waveform in bands; `empty` for a file too long for one.
    pub(super) fn fine_wave((id, fine): (String, Option<FineWave>)) -> Brought {
        let values = fine.as_ref().map_or(0, |fine| fine.low.len());
        Brought {
            told: told(
                Property::Page(Page::WaveFine),
                views::fine_wave(&id, fine.as_ref()),
            ),
            outcome: filled(values),
            songs: Vec::new(),
            said: Vec::new(),
            then: Then::Nothing,
        }
    }

    /// Of which song, and its bars; `empty` without a grid worth trusting.
    pub(super) fn grid((id, beats): (String, Option<SongBeats>)) -> Brought {
        let bars = beats.as_ref().map_or(0, |beats| beats.downbeats.len());
        Brought {
            told: told(Property::Page(Page::Grid), views::grid(&id, beats.as_ref())),
            outcome: filled(bars),
            songs: Vec::new(),
            said: Vec::new(),
            then: Then::Nothing,
        }
    }

    /// Songs put into a playlist, or another edit of one: no rows to be empty.
    pub(super) fn added() -> Brought {
        Brought {
            told: None,
            outcome: Outcome::Ok,
            songs: Vec::new(),
            said: Vec::new(),
            then: Then::Nothing,
        }
    }

    /// The stations on the dial.
    pub(super) fn stations(listed: Vec<Listed>) -> Brought {
        Brought {
            told: told(Property::Page(Page::Stations), views::stations(&listed)),
            outcome: filled(listed.len()),
            songs: Vec::new(),
            said: Vec::new(),
            then: Then::Nothing,
        }
    }

    /// The internet radios the server keeps.
    pub(super) fn radios(radios: Vec<InternetRadio>) -> Brought {
        Brought {
            told: told(Property::Page(Page::Radios), views::radios(&radios)),
            outcome: filled(radios.len()),
            songs: Vec::new(),
            said: Vec::new(),
            then: Then::Nothing,
        }
    }

    /// The places of the world's internet radios.
    pub(super) fn places(directory: &RadioDirectory, lang: Lang) -> Brought {
        let json = views::places(directory, lang);
        Brought {
            told: told(Property::Page(Page::Places), json),
            outcome: filled(directory.places.len()),
            ..Brought::added()
        }
    }

    /// The stations of one place.
    pub(super) fn place(directory: &RadioDirectory, place: &RadioPlace) -> Brought {
        let json = views::place(directory, place);
        Brought {
            told: told(Property::Page(Page::Place), json),
            outcome: filled(place.stations.len()),
            ..Brought::added()
        }
    }

    /// What of the list holds every word of `text`.
    pub(super) fn place_hits(
        directory: &RadioDirectory,
        text: &str,
        found: &RadioFound,
    ) -> Brought {
        let json = views::place_hits(directory, text, found);
        Brought {
            told: told(Property::Page(Page::PlaceHits), json),
            outcome: filled(found.places.len() + found.stations.len()),
            ..Brought::added()
        }
    }

    /// The headphones found for `text`, with their profiles.
    pub(super) fn headphones(text: &str, hits: &[Headphone]) -> Brought {
        Brought {
            told: told(
                Property::Page(Page::Headphones),
                views::headphones(text, hits),
            ),
            outcome: filled(hits.len()),
            ..Brought::added()
        }
    }

    /// The stations kept, `count` of them.
    pub(super) fn kept(count: usize) -> Brought {
        Brought {
            outcome: filled(count),
            then: Then::TellKept,
            ..Brought::added()
        }
    }

    /// The station of the list asked for, and where it is.
    pub(super) fn tuned_listed(station: RadioStation, place: String) -> Brought {
        Brought {
            then: Then::TuneListed(Box::new(station), place),
            ..Brought::added()
        }
    }

    /// The station of the list of the run before.
    pub(super) fn listed_back(station: RadioStation, place: String) -> Brought {
        Brought {
            then: Then::ListedBack(Box::new(station), place),
            ..Brought::added()
        }
    }

    /// Nothing was asked of anybody: the person has not said yes.
    pub(super) fn refused() -> Brought {
        Brought {
            outcome: Outcome::Failed(NO_CONSENT.into()),
            ..Brought::added()
        }
    }

    /// The internet radio of the run before.
    pub(super) fn live_back(radio: InternetRadio) -> Brought {
        let mut brought = Brought::tuned_live(radio);
        if let Then::TuneLive(radio) = brought.then {
            brought.then = Then::LiveBack(radio);
        }
        brought
    }

    /// The internet radio asked for.
    pub(super) fn tuned_live(radio: InternetRadio) -> Brought {
        Brought {
            then: Then::TuneLive(radio),
            ..Brought::added()
        }
    }

    /// The station asked for plays already.
    pub(super) fn on_air() -> Brought {
        Brought::added()
    }

    /// The songs of the station tuned to.
    pub(super) fn tuned((station, pool): (Station, Vec<Song>)) -> Brought {
        Brought {
            told: None,
            outcome: filled(pool.len()),
            songs: pool.clone(),
            // None: the song playing is asked anew.
            said: Vec::new(),
            then: Then::Tune(station, pool),
        }
    }

    /// The songs of a playlist in their new order.
    pub(super) fn smoothed(songs: Vec<Song>) -> Brought {
        let ids = songs.iter().map(|song| song.id.clone()).collect();
        Brought {
            told: None,
            outcome: filled(songs.len()),
            songs,
            // None: the song playing is asked anew.
            said: Vec::new(),
            then: Then::PlayOrder(ids),
        }
    }

    /// Of which playlist, and the songs that would fit it.
    pub(super) fn suggestions((id, songs): (String, Vec<Song>)) -> Brought {
        Brought {
            told: told(
                Property::Page(Page::Suggestions),
                views::suggestions(&id, &songs),
            ),
            outcome: filled(songs.len()),
            said: songs.iter().map(Said::from).collect(),
            songs,
            then: Then::Nothing,
        }
    }

    /// The songs a radio starts from.
    pub(super) fn seeds(seeds: Vec<Song>) -> Brought {
        Brought {
            told: None,
            outcome: filled(seeds.len()),
            songs: seeds.clone(),
            // None: the song playing is asked anew.
            said: Vec::new(),
            then: Then::StartRadio(seeds),
        }
    }
}

fn told(property: Property, json: Value) -> Option<Update> {
    Some(tell::set(property, json.to_string()))
}

fn filled(rows: usize) -> Outcome {
    match rows {
        0 => Outcome::Empty,
        _ => Outcome::Ok,
    }
}

#[cfg(test)]
mod tests;
