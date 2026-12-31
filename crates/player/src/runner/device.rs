//! Tells the core's device sounds which output is heard, and carries out what comes of it.

use klang_engine::{DEFAULT_OUTPUT, Opened, SinkNews, SinkWatch};

use super::Runner;
use crate::core::{SoundSync, follow_device_sound, heard_on};
use crate::{EqDevice, Event, NotAlone};

/// The devices that play where the sound server's default does.
const SERVERS: [&str; 3] = [DEFAULT_OUTPUT, "alsa:pipewire", "alsa:pulse"];

/// What asks the sound server for the default output; nothing in a test.
const PACTL: Option<&str> = if cfg!(test) { None } else { Some("pactl") };

pub(super) struct Devices {
    /// `pactl`, or in a test what stands in for it.
    program: Option<String>,
    /// Runs while a sound server's device is open and each device has its own sound.
    watch: Option<SinkWatch>,
}

impl Default for Devices {
    fn default() -> Self {
        Devices {
            program: PACTL.map(String::from),
            watch: None,
        }
    }
}

impl Devices {
    /// Asks `program` instead of `pactl`.
    #[cfg(all(test, feature = "demo"))]
    pub(super) fn asking(program: String) -> Devices {
        Devices {
            program: Some(program),
            ..Devices::default()
        }
    }

    /// The device `output` stands for; none while that is not known.
    fn heard(&mut self, output: Option<&Opened>) -> Option<EqDevice> {
        let id = &output?.id;
        let plain = |id: &str| {
            let id = id.to_string();
            Some(EqDevice { id, name: None })
        };
        if !SERVERS.contains(&id.as_str()) {
            self.watch = None;
            return plain(id);
        }
        let Some(program) = &self.program else {
            return plain(id);
        };
        match self
            .watch
            .get_or_insert_with(|| SinkWatch::start(program))
            .news()
        {
            SinkNews::Pending => None,
            SinkNews::Unknown => plain(id),
            SinkNews::Known(sink) => Some(EqDevice {
                id: sink.key,
                name: Some(sink.name),
            }),
        }
    }
}

impl Runner {
    /// What the status says of the output `open`: as the person chose it, why the card is
    /// not open alone, and whose sound it has, which is followed here.
    pub(super) fn output_now(
        &mut self,
        open: Option<Opened>,
    ) -> (Option<Opened>, Option<NotAlone>, Option<EqDevice>) {
        // Against what was asked: in a test run `KLANG_DEVICE` stands for the choice.
        let chosen = crate::output_device(self.applied.output.device.clone());
        let output = open.map(|open| heard_on(open, chosen.as_deref(), self.outlet));
        let wanted = self.applied.output.asked();
        let not_alone = self.refusal.now(output.as_ref(), wanted);
        let device = self.follow_device(output.as_ref());
        (output, not_alone, device)
    }

    fn follow_device(&mut self, output: Option<&Opened>) -> Option<EqDevice> {
        let heard = match self.applied.eq_per_device {
            true => self.devices.heard(output),
            false => {
                self.devices.watch = None;
                None
            }
        };
        let open = heard.as_ref().map(|device| device.id.as_str());
        // Not waited for: a save may hold it; the next tick follows.
        let mut followed = None;
        self.parts.settings.try_edit(|settings| {
            let sync = follow_device_sound(settings, open);
            followed = Some((sync, settings.eq_per_device, settings.dsp.clone()));
        });
        let Some((sync, per_device, dsp)) = followed else {
            return heard;
        };

        // The cell is the truth: a settings command on its way may be older than a switch.
        if per_device && dsp != self.applied.dsp {
            self.parts.engine.set_dsp(&dsp);
            self.applied.dsp = dsp;
        }
        if sync == SoundSync::Changed {
            let _ = self.wires.events.send(Event::DeviceSound);
        }
        heard
    }
}
