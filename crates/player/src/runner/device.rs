//! Tells the core's device sounds which output is heard, and carries out what comes of it.

use klang_engine::{DEFAULT_OUTPUT, Opened, SinkNews, SinkWatch};

use super::Runner;
use crate::core::{DeviceSounds, SoundSync, heard_on};
use crate::{EqDevice, Event, NotAlone};

/// What asks the sound server for the default output; nothing in a test.
const PACTL: Option<&str> = if cfg!(test) { None } else { Some("pactl") };

#[derive(Default)]
pub(super) struct Devices {
    sounds: DeviceSounds,
    /// Runs while the default device is open and each device has its own sound.
    watch: Option<SinkWatch>,
}

impl Devices {
    /// The device `output` stands for; none while that is not known.
    fn heard(&mut self, output: Option<&Opened>) -> Option<EqDevice> {
        let id = &output?.id;
        let plain = |id: &str| {
            let id = id.to_string();
            Some(EqDevice { id, name: None })
        };
        if id != DEFAULT_OUTPUT {
            self.watch = None;
            return plain(id);
        }
        let Some(program) = PACTL else {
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
        let per_device = self.parts.settings.get().eq_per_device;
        let heard = match per_device {
            true => self.devices.heard(output),
            false => {
                self.devices.watch = None;
                None
            }
        };
        let mut sync = SoundSync::Same;
        let sounds = &mut self.devices.sounds;
        let open = heard.as_ref().map(|device| device.id.as_str());
        self.parts
            .settings
            .edit(|settings| sync = sounds.follow(settings, open));

        // The cell is the truth: a settings command on its way may be older than a switch.
        let dsp = self.parts.settings.get().dsp;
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
