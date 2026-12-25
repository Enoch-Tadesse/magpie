use std::{
    io::{self, Write},
    thread,
    time::{Duration, Instant},
};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use tracing::{debug, error};
use x11rb::{
    CURRENT_TIME, NONE, atom_manager,
    connection::Connection,
    errors::ReplyOrIdError,
    protocol::{
        Event,
        xfixes::{ConnectionExt as _, SelectionEventMask},
        xproto::{
            Atom, AtomEnum, ConnectionExt as _, CreateWindowAux, EventMask, GetPropertyReply,
            Property, Window, WindowClass,
        },
    },
    rust_connection::RustConnection,
};

use super::{Error, Result};
use crate::platform::recorder::Recorder;

/// Applications often announce one copy several times in quick succession.
const SETTLE: Duration = Duration::from_millis(50);

/// How long the owner of the clipboard may take for its next answer.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(3);

atom_manager! {
    Atoms: AtomsCookie {
        CLIPBOARD,
        INCR,
        TARGETS,
        MAGPIE_DATA,
    }
}

/// Why a transfer ended early.
#[derive(Debug, thiserror::Error)]
enum TransferError {
    #[error("the clipboard changed again")]
    Superseded,
    #[error("the owner of the clipboard does not respond")]
    Timeout,
    #[error("the owner of the clipboard refused the format")]
    Refused,
    #[error("the clipboard contents could not be passed on: {0}")]
    Pipe(io::Error),
    #[error("the X server refused a request: {0}")]
    Rejected(ReplyOrIdError),
    #[error(transparent)]
    Server(#[from] Error),
}

impl<E: Into<ReplyOrIdError>> From<E> for TransferError {
    fn from(error: E) -> Self {
        match error.into() {
            error @ ReplyOrIdError::X11Error(_) => Self::Rejected(error),
            error => Self::Server(error.into()),
        }
    }
}

/// Records clipboard changes from now on, in a thread of its own.
pub fn watch(recorder: Recorder) -> Result {
    let (connection, screen) = x11rb::connect(None)?;
    let root = connection.setup().roots[screen].root;
    let atoms = Atoms::new(&connection)?.reply()?;
    connection.xfixes_query_version(5, 0)?.reply()?;
    connection
        .xfixes_select_selection_input(
            root,
            atoms.CLIPBOARD,
            SelectionEventMask::SET_SELECTION_OWNER,
        )?
        .check()?;
    debug!("watching the clipboard with XFIXES");

    let mut watcher = Watcher { connection, root, atoms, recorder, changed: false };
    thread::Builder::new().name("clipboard".to_owned()).spawn(move || {
        if let Err(error) = watcher.run() {
            error!(%error, "no longer recording what is copied");
        }
    })?;
    Ok(())
}

struct Watcher {
    connection: RustConnection,
    root: Window,
    atoms: Atoms,
    recorder: Recorder,
    /// Whether there is a clipboard change that was not looked at yet.
    changed: bool,
}

impl Watcher {
    fn run(&mut self) -> Result {
        loop {
            while !self.changed {
                let event = self.connection.wait_for_event()?;
                self.note_change(&event);
            }
            thread::sleep(SETTLE);
            while self.connection.poll_for_event()?.is_some() {}
            self.changed = false;
            match self.capture() {
                Ok(()) => {}
                Err(TransferError::Server(error)) => return Err(error),
                Err(reason) => debug!(%reason, "not recording clipboard change"),
            }
        }
    }

    fn note_change(&mut self, event: &Event) {
        if let Event::XfixesSelectionNotify(event) = event {
            self.changed |= event.owner != NONE;
        }
    }

    fn capture(&mut self) -> Result<(), TransferError> {
        // A new window each time, so that late answers cannot be mistaken for
        // those to a later request.
        let requestor = self.connection.generate_id()?;
        self.connection.create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            requestor,
            self.root,
            0,
            0,
            1,
            1,
            0,
            WindowClass::INPUT_ONLY,
            x11rb::COPY_FROM_PARENT,
            &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
        )?;
        let result = self.capture_with(requestor);
        self.connection.destroy_window(requestor)?;
        self.connection.flush()?;
        result
    }

    fn capture_with(&mut self, requestor: Window) -> Result<(), TransferError> {
        let mut targets = Vec::new();
        self.transfer(requestor, self.atoms.TARGETS, &mut targets)?;
        let (targets, _) = targets.as_chunks();
        let targets: Vec<Atom> = targets.iter().map(|atom| Atom::from_ne_bytes(*atom)).collect();
        let names = self.atom_names(&targets)?;

        let Some(recording) = self.recorder.start(&names) else { return Ok(()) };
        for (mime_type, pipe) in &recording.formats {
            let Some(index) = names.iter().position(|name| name == mime_type) else { continue };
            let mut pipe = io::PipeWriter::from(pipe.try_clone().map_err(TransferError::Pipe)?);
            match self.transfer(requestor, targets[index], &mut pipe) {
                // The other formats may still be fine.
                Ok(()) | Err(TransferError::Refused) => {}
                Err(error) => return Err(error),
            }
        }
        self.recorder.finish(recording);
        Ok(())
    }

    fn atom_names(&self, atoms: &[Atom]) -> Result<Vec<String>, TransferError> {
        let cookies = atoms
            .iter()
            .map(|atom| self.connection.get_atom_name(*atom))
            .collect::<Result<Vec<_>, _>>()?;
        cookies
            .into_iter()
            .map(|cookie| Ok(String::from_utf8_lossy(&cookie.reply()?.name).into_owned()))
            .collect()
    }

    /// Has the owner of the clipboard send all of it in the format `target`.
    fn transfer(
        &mut self,
        requestor: Window,
        target: Atom,
        output: &mut impl Write,
    ) -> Result<(), TransferError> {
        self.connection.convert_selection(
            requestor,
            self.atoms.CLIPBOARD,
            target,
            self.atoms.MAGPIE_DATA,
            CURRENT_TIME,
        )?;
        let property = self.wait_for(|event| match event {
            Event::SelectionNotify(event)
                if event.requestor == requestor && event.target == target =>
            {
                Some(event.property)
            }
            _ => None,
        })?;
        if property == NONE {
            return Err(TransferError::Refused);
        }

        let reply = self.take_property(requestor)?;
        if reply.type_ != self.atoms.INCR {
            return output.write_all(&reply.value).map_err(TransferError::Pipe);
        }
        // Too much for one request: it comes in pieces, each sent when the
        // previous one was deleted, with an empty one at the end.
        loop {
            self.wait_for(|event| match event {
                Event::PropertyNotify(event)
                    if event.window == requestor && event.state == Property::NEW_VALUE =>
                {
                    Some(())
                }
                _ => None,
            })?;
            let piece = self.take_property(requestor)?.value;
            if piece.is_empty() {
                return Ok(());
            }
            output.write_all(&piece).map_err(TransferError::Pipe)?;
        }
    }

    fn take_property(&self, window: Window) -> Result<GetPropertyReply, TransferError> {
        let property = self.atoms.MAGPIE_DATA;
        let cookie =
            self.connection.get_property(true, window, property, AtomEnum::ANY, 0, u32::MAX)?;
        Ok(cookie.reply()?)
    }

    /// Waits for an event `select` picks something from.
    fn wait_for<T>(&mut self, select: impl Fn(&Event) -> Option<T>) -> Result<T, TransferError> {
        let deadline = Instant::now() + ANSWER_TIMEOUT;
        self.connection.flush()?;
        loop {
            while let Some(event) = self.connection.poll_for_event()? {
                self.note_change(&event);
                if self.changed {
                    return Err(TransferError::Superseded);
                }
                if let Some(selected) = select(&event) {
                    return Ok(selected);
                }
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(TransferError::Timeout);
            }
            let timeout = Timespec::try_from(remaining).map_err(io::Error::other);
            let mut fds = [PollFd::new(self.connection.stream(), PollFlags::IN)];
            timeout
                .and_then(|timeout| Ok(poll(&mut fds, Some(&timeout))?))
                .map_err(|error| TransferError::Server(error.into()))?;
        }
    }
}
