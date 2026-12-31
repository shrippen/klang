//! The plays still to be told (`core::Outbox`): kept in `unsent.yaml` beside the listening
//! log, told one at a time in the pool.

use std::path::PathBuf;
use std::time::Instant;

use crossbeam_channel::{Receiver, Sender};

use crate::core::{Outbox, Outcome};
use crate::keep;
use crate::library::Library;
use crate::pool::Pool;
use crate::settings::SettingsCell;

/// What the jobs tell back.
pub(super) enum News {
    Tried(Outcome),
    /// The server answered something else.
    Answers,
}

pub(super) struct Mail {
    library: Library,
    /// None: no server to tell later, plays are not kept.
    outbox: Option<Outbox>,
    file: PathBuf,
    news: (Sender<News>, Receiver<News>),
}

impl Mail {
    pub(super) fn new(library: Library) -> Mail {
        let file = library.history_file().with_file_name(keep::UNSENT_FILE);
        let account = library.account();
        let outbox = account.map(|account| Outbox::new(account, keep::read_unsent(&file)));

        Mail {
            library,
            outbox,
            file,
            news: crossbeam_channel::unbounded(),
        }
    }

    pub(super) fn news(&self) -> Sender<News> {
        self.news.0.clone()
    }

    /// The song `id` counted at `at` (Unix seconds). Written down before it is sent: klang
    /// may close meanwhile.
    pub(super) fn counted(&mut self, id: String, at: i64) {
        let Some(outbox) = &mut self.outbox else {
            return;
        };
        outbox.add(id, at);
        self.keep();
    }

    /// Takes in what came and sends what is due. `settings` say where the person allowed the
    /// password to go over http, which the server's list needs.
    pub(super) fn tick(&mut self, pool: &Pool, settings: &SettingsCell) {
        let Some(outbox) = &mut self.outbox else {
            return;
        };
        let now = Instant::now();
        let mut changed = false;
        for news in self.news.1.try_iter() {
            match news {
                News::Tried(outcome) => {
                    outbox.done(outcome, now);
                    changed = true;
                }
                News::Answers => outbox.heard(),
            }
        }
        let play = outbox.next(now);
        // Kept as tried before it leaves.
        if changed || play.is_some() {
            self.keep();
        }
        let Some(play) = play else {
            return;
        };
        let (library, news) = (self.library.clone(), self.news());
        let yes = settings.get().navidrome.plain_login;
        pool.run(move || {
            library.allow_plain_login(&yes);
            let _ = news.send(News::Tried(library.tell(&play)));
        });
    }

    fn keep(&self) {
        if let Some(outbox) = &self.outbox {
            let _ = keep::write_unsent(&self.file, outbox.plays());
        }
    }
}
