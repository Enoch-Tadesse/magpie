use std::{
    mem,
    os::fd::{AsFd, BorrowedFd},
    sync::{Mutex, PoisonError},
    thread,
    time::Duration,
};

use tracing::{debug, error};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop, event_created_child,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_registry::WlRegistry, wl_seat::WlSeat},
};
use wayland_protocols::ext::data_control::v1::client::{
    ext_data_control_device_v1::{self, ExtDataControlDeviceV1},
    ext_data_control_manager_v1::ExtDataControlManagerV1,
    ext_data_control_offer_v1::{self, ExtDataControlOfferV1},
};
use wayland_protocols_wlr::data_control::v1::client::{
    zwlr_data_control_device_v1::{self, ZwlrDataControlDeviceV1},
    zwlr_data_control_manager_v1::ZwlrDataControlManagerV1,
    zwlr_data_control_offer_v1::{self, ZwlrDataControlOfferV1},
};

use super::{Error, Result, unsupported};
use crate::platform::recorder::Recorder;

/// Applications often announce one copy several times in quick succession.
const SETTLE: Duration = Duration::from_millis(50);

/// Records clipboard changes from now on, in a thread of its own.
pub fn watch(recorder: Recorder) -> Result {
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<Watcher>(&connection)?;
    let handle = queue.handle();
    let seat: WlSeat = globals.bind(&handle, 1..=1, ()).map_err(unsupported("wl_seat"))?;
    if let Ok(manager) = globals.bind::<ExtDataControlManagerV1, _, _>(&handle, 1..=1, ()) {
        debug!("watching the clipboard with ext-data-control");
        manager.get_data_device(&seat, &handle, ());
    } else {
        let manager: ZwlrDataControlManagerV1 =
            globals.bind(&handle, 1..=1, ()).map_err(unsupported("ext-data-control"))?;
        debug!("watching the clipboard with wlr-data-control");
        manager.get_data_device(&seat, &handle, ());
    }

    let mut watcher = Watcher { recorder, selection: None, changed: false, finished: false };
    // The compositor first reports what was copied before Magpie started.
    queue.roundtrip(&mut watcher)?;
    watcher.changed = false;

    thread::Builder::new().name("clipboard".to_owned()).spawn(move || {
        if let Err(error) = watcher.run(&connection, &mut queue) {
            error!(%error, "no longer recording what is copied");
        }
    })?;
    Ok(())
}

struct Watcher {
    recorder: Recorder,
    selection: Option<Offer>,
    /// Whether `selection` is new.
    changed: bool,
    finished: bool,
}

impl Watcher {
    fn run(&mut self, connection: &Connection, queue: &mut EventQueue<Self>) -> Result {
        while !self.finished {
            queue.blocking_dispatch(self)?;
            if self.changed {
                thread::sleep(SETTLE);
                queue.roundtrip(self)?;
                self.changed = false;
                self.capture(connection)?;
            }
        }
        Err(Error::Finished)
    }

    fn capture(&self, connection: &Connection) -> Result {
        let Some(offer) = &self.selection else { return Ok(()) };
        let Some(recording) = self.recorder.start(&offer.mime_types()) else { return Ok(()) };
        // The owner of the clipboard writes to the pipes directly, and closes
        // them when it is done.
        for (mime_type, pipe) in &recording.formats {
            offer.receive(mime_type.clone(), pipe.as_fd());
        }
        connection.flush()?;
        self.recorder.finish(recording);
        Ok(())
    }

    fn select(&mut self, offer: Option<Offer>) {
        self.changed = offer.is_some();
        if let Some(previous) = mem::replace(&mut self.selection, offer) {
            previous.destroy();
        }
    }
}

/// The formats of an offer, which arrive before it is selected.
#[derive(Debug, Default)]
struct MimeTypes(Mutex<Vec<String>>);

impl MimeTypes {
    fn add(&self, mime_type: String) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).push(mime_type);
    }

    fn list(&self) -> Vec<String> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

#[derive(Debug)]
enum Offer {
    Ext(ExtDataControlOfferV1),
    Wlr(ZwlrDataControlOfferV1),
}

impl Offer {
    fn mime_types(&self) -> Vec<String> {
        let mime_types = match self {
            Self::Ext(offer) => offer.data::<MimeTypes>(),
            Self::Wlr(offer) => offer.data::<MimeTypes>(),
        };
        mime_types.map(MimeTypes::list).unwrap_or_default()
    }

    fn receive(&self, mime_type: String, pipe: BorrowedFd<'_>) {
        match self {
            Self::Ext(offer) => offer.receive(mime_type, pipe),
            Self::Wlr(offer) => offer.receive(mime_type, pipe),
        }
    }

    fn destroy(&self) {
        match self {
            Self::Ext(offer) => offer.destroy(),
            Self::Wlr(offer) => offer.destroy(),
        }
    }
}

/// The two protocols are the same except for the names.
macro_rules! handle_data_control {
    ($variant:ident, $manager:ty, $device_module:ident::$device:ident,
     $offer_module:ident::$offer:ident) => {
        delegate_noop!(Watcher: $manager);

        impl Dispatch<$device, ()> for Watcher {
            fn event(
                watcher: &mut Self,
                _: &$device,
                event: $device_module::Event,
                (): &(),
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
                match event {
                    $device_module::Event::Selection { id } => {
                        watcher.select(id.map(Offer::$variant));
                    }
                    $device_module::Event::PrimarySelection { id: Some(offer) } => offer.destroy(),
                    $device_module::Event::Finished => watcher.finished = true,
                    _ => {}
                }
            }

            event_created_child!(Self, $device, [
                $device_module::EVT_DATA_OFFER_OPCODE => ($offer, MimeTypes::default()),
            ]);
        }

        impl Dispatch<$offer, MimeTypes> for Watcher {
            fn event(
                _: &mut Self,
                _: &$offer,
                event: $offer_module::Event,
                mime_types: &MimeTypes,
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
                if let $offer_module::Event::Offer { mime_type } = event {
                    mime_types.add(mime_type);
                }
            }
        }
    };
}

handle_data_control!(
    Ext,
    ExtDataControlManagerV1,
    ext_data_control_device_v1::ExtDataControlDeviceV1,
    ext_data_control_offer_v1::ExtDataControlOfferV1
);
handle_data_control!(
    Wlr,
    ZwlrDataControlManagerV1,
    zwlr_data_control_device_v1::ZwlrDataControlDeviceV1,
    zwlr_data_control_offer_v1::ZwlrDataControlOfferV1
);
delegate_noop!(Watcher: ignore WlSeat);

impl Dispatch<WlRegistry, GlobalListContents> for Watcher {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
