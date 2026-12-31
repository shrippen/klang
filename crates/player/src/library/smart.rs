//! Smart playlists: their rules, which the server fills them by.

use klang_navidrome::Rules;
use klang_navidrome::SignInFor;

use super::{Error, Library};
use crate::PlainYes;

/// Songs looked at to tell whether the library carries tempos.
const BPM_SAMPLE: usize = 50;

/// What the editor of rules opens.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RulesPage {
    pub name: String,
    pub rules: Option<Rules>,
    /// False: a playlist whose rules klang cannot express.
    pub editable: bool,
    /// Whether songs say their tempo, so that a rule on it can find any.
    pub bpm: bool,
    /// Nothing was asked of the server at this address: signing in would send the password
    /// readable over http, and the person has not said yes to that.
    pub plain: Option<String>,
}

impl Library {
    /// Where the person said yes to a readable sign-in, and what for.
    pub fn allow_plain_login(&self, yes: &PlainYes) {
        if let Ok(source) = self.source() {
            // In this order: the yes for the plays covers the rules.
            source.allow_plain_login(&yes.rules, SignInFor::Rules);
            source.allow_plain_login(&yes.plays, SignInFor::Plays);
        }
    }

    /// The rules of the playlist `id`, or none for one to be made. Signs in where that is
    /// needed, so the editor fails at once if it cannot save.
    pub fn rules_page(&self, id: Option<&str>) -> Result<RulesPage, Error> {
        let source = self.source()?;
        if let Some(address) = source.login_needs_yes(SignInFor::Rules)? {
            return Ok(RulesPage {
                plain: Some(address),
                ..RulesPage::default()
            });
        }
        let list = match id {
            Some(id) => Some(source.smart_list(id)?),
            None => {
                source.check_rules_access()?;
                None
            }
        };
        let songs = source.random(BPM_SAMPLE)?;
        let (name, rules) = list.map(|list| (list.name, list.rules)).unwrap_or_default();

        Ok(RulesPage {
            name,
            editable: id.is_none() || rules.is_some(),
            rules,
            plain: None,
            bpm: songs.iter().any(|song| song.bpm.is_some_and(|bpm| bpm > 0)),
        })
    }

    pub fn create_smart(&self, name: &str, rules: &Rules) -> Result<(), Error> {
        self.source()?.create_smart(name, rules)
    }

    pub fn update_smart(&self, id: &str, name: &str, rules: &Rules) -> Result<(), Error> {
        self.source()?.update_smart(id, name, rules)
    }
}
