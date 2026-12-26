//! The abstracted driver layer of the split keyboard.
//!
use core::cell::Cell;

use embassy_futures::select::{Either, select};
use embassy_time::{Instant, with_deadline};
use embassy_sync::blocking_mutex::Mutex as BlockingMutex;
use futures::FutureExt;
use rmk_types::battery::BatteryStatus;
#[cfg(feature = "rynk")]
use rmk_types::protocol::rynk::PeripheralStatus;

use super::{PERIPHERAL_TIMEOUT, PeripheralMatrixConfig, SplitMessage};
#[cfg(feature = "dfu_split")]
use crate::event::DfuCmdEvent;
#[cfg(feature = "_ble")]
use crate::event::{BatteryStatusEvent, PeripheralBatteryEvent};
use crate::event::{
    KeyPos, KeyboardEvent, KeyboardEventSource, PeripheralConnectedEvent, SubscribableEvent, publish_event, publish_event_async,
};

#[derive(Debug, Clone, Copy)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub(crate) enum SplitDriverError {
    SerialError,
    EmptyMessage,
    DeserializeError,
    SerializeError,
    BleError(u8),
    Disconnected,
}

/// Split message reader from other split devices
pub(crate) trait SplitReader {
    async fn read(&mut self) -> Result<SplitMessage, SplitDriverError>;
}

/// Split message writer to other split devices
pub(crate) trait SplitWriter {
    async fn write(&mut self, message: &SplitMessage) -> Result<usize, SplitDriverError>;
}

/// Live per-peripheral status. Latched here in the transport-agnostic split
/// layer so host services can read a current snapshot at any time, even when
/// no host session was active when the change happened. Wired peripherals
/// never report a battery, so theirs stays `Unavailable`.
#[derive(Copy, Clone, PartialEq, Eq)]
struct PeripheralSlot {
    connected: bool,
    battery: BatteryStatus,
}

static PERIPHERAL_SLOTS: BlockingMutex<crate::RawMutex, Cell<[PeripheralSlot; crate::SPLIT_PERIPHERALS_NUM]>> =
    BlockingMutex::new(Cell::new(
        [PeripheralSlot {
            connected: false,
            battery: BatteryStatus::Unavailable,
        }; crate::SPLIT_PERIPHERALS_NUM],
    ));

/// Read-modify-write peripheral `id`'s slot. Returns `false` when `id` is out
/// of range or the slot didn't change, so callers skip publishing.
fn update_slot(id: usize, f: impl FnOnce(&mut PeripheralSlot)) -> bool {
    PERIPHERAL_SLOTS.lock(|slots| {
        let mut all = slots.get();
        let Some(slot) = all.get_mut(id) else {
            return false;
        };
        let prev = *slot;
        f(slot);
        if *slot == prev {
            return false;
        }
        slots.set(all);
        true
    })
}

/// Latch peripheral `id`'s connected state and broadcast the change.
pub(crate) fn set_peripheral_connected(id: usize, connected: bool) {
    if update_slot(id, |s| s.connected = connected) {
        publish_event(PeripheralConnectedEvent { id, connected });
    }
}

/// Latch peripheral `id`'s battery status and broadcast the change.
#[cfg(feature = "_ble")]
pub(crate) fn set_peripheral_battery(id: usize, battery: BatteryStatus) {
    if update_slot(id, |s| s.battery = battery) {
        publish_event(PeripheralBatteryEvent {
            id,
            state: BatteryStatusEvent(battery),
        });
    }
}

/// Latest battery status reported by peripheral `id`.
#[cfg(feature = "_ble")]
pub(crate) fn current_peripheral_battery_status(id: usize) -> Option<BatteryStatus> {
    PERIPHERAL_SLOTS.lock(|slots| slots.get().get(id).map(|slot| slot.battery))
}

/// Latched connected state of peripheral `id` (`false` when out of range).
/// Read this instead of relying on a single `PeripheralConnectedEvent` edge,
/// which a subscriber created after the first heartbeat would miss.
pub fn current_peripheral_connected(id: usize) -> bool {
    PERIPHERAL_SLOTS.lock(|slots| slots.get().get(id).is_some_and(|s| s.connected))
}

/// Latest snapshot for peripheral `id`, or `None` when `id` is out of range.
#[cfg(feature = "rynk")]
pub(crate) fn current_peripheral_status(id: usize) -> Option<PeripheralStatus> {
    PERIPHERAL_SLOTS.lock(|slots| {
        slots.get().get(id).map(|s| PeripheralStatus {
            connected: s.connected,
            battery: s.battery,
        })
    })
}

#[cfg(all(test, feature = "_ble"))]
mod tests {
    use rmk_types::battery::ChargeState;

    use super::{current_peripheral_battery_status, set_peripheral_battery};

    #[test]
    fn caches_latest_peripheral_battery_status() {
        let status = rmk_types::battery::BatteryStatus::Available {
            charge_state: ChargeState::Discharging,
            level: Some(73),
        };

        set_peripheral_battery(0, status);

        assert_eq!(current_peripheral_battery_status(0), Some(status));
        assert_eq!(current_peripheral_battery_status(crate::SPLIT_PERIPHERALS_NUM), None);
    }
}

/// Keys one peripheral can hold at once; further presses are ignored.
const MAX_HELD_KEYS: usize = 32;

/// PeripheralManager runs on the central and manages communication with one split peripheral.
/// It publishes input events from that peripheral and sends the central's state changes back.
pub(crate) struct PeripheralManager<T: SplitReader + SplitWriter> {
    /// Receiver
    pub(crate) transceiver: T,
    /// Peripheral id
    pub(crate) id: usize,
    /// This peripheral's matrix size and placement in the central's keymap
    matrix_config: PeripheralMatrixConfig,
    /// Keys (central keymap position) this peripheral holds down, released if it goes away.
    held_keys: heapless::Vec<KeyPos, MAX_HELD_KEYS>,
    #[cfg(feature = "dfu_split")]
    pub(crate) passthrough_crc: crate::crc32::Crc32,
    /// Whether to skip hash comparison and always flash firmware.
    #[cfg(feature = "dfu_split")]
    pub(crate) policy: crate::split::dfu::UpdatePolicy,
    /// Set after a chunk fails all retries — aborts subsequent writes.
    #[cfg(feature = "dfu_split")]
    pub(crate) dfu_aborted: bool,
}

impl<T: SplitReader + SplitWriter> PeripheralManager<T> {
    pub(crate) fn new(
        transceiver: T,
        id: usize,
        matrix_config: PeripheralMatrixConfig,
        #[cfg(feature = "dfu_split")] policy: crate::split::dfu::UpdatePolicy,
    ) -> Self {
        Self {
            transceiver,
            matrix_config,
            held_keys: heapless::Vec::new(),
            id,
            #[cfg(feature = "dfu_split")]
            passthrough_crc: crate::crc32::Crc32::new(),
            #[cfg(feature = "dfu_split")]
            policy,
            #[cfg(feature = "dfu_split")]
            dfu_aborted: false,
        }
    }

    /// Send a message to the peripheral, returning Err on disconnect.
    pub(crate) async fn send(&mut self, msg: &SplitMessage) -> Result<(), ()> {
        debug!("Sending message to peripheral {}: {:?}", self.id, msg);
        match self.transceiver.write(msg).await {
            Ok(_) => Ok(()),
            Err(SplitDriverError::Disconnected) => Err(()),
            Err(e) => {
                error!("SplitDriver write error: {:?}", e);
                Err(())
            }
        }
    }

    /// Run the manager.
    ///
    /// The manager receives from the peripheral and publishes input events.
    /// It also syncs the central's `ConnectionStatus` to the peripheral on every
    /// change as an informational signal
    pub(crate) async fn run(mut self) {
        use crate::event::EventSubscriber;

        let mut indicator_sub = crate::event::LedIndicatorEvent::subscriber();
        let mut layer_sub = crate::event::LayerChangeEvent::subscriber();
        let mut indicator_state_sub = crate::event::IndicatorStateEvent::subscriber();
        // Subscribe before the initial send so any change racing past the
        // snapshot is still delivered to us.
        let mut connection_sub = crate::event::ConnectionStatusChangeEvent::subscriber();
        #[cfg(feature = "_ble")]
        let mut clear_peer_sub = crate::event::ClearPeerEvent::subscriber();
        #[cfg(feature = "display")]
        let mut wpm_sub = crate::event::WpmUpdateEvent::subscriber();
        #[cfg(feature = "display")]
        let mut modifier_sub = crate::event::ModifierEvent::subscriber();
        let mut sleep_sub = crate::event::SleepStateEvent::subscriber();
        #[cfg(feature = "dfu_split")]
        let mut dfu_sub = DfuCmdEvent::subscriber();

        // Last values forwarded to the peripheral, resent whenever it (re)appears:
        // a wired peripheral is powered through the TRRS and cold-boots on reconnect.
        let mut layer = 0u8;
        let mut indicator_state = crate::event::IndicatorStateEvent::default();
        // Liveness from `SplitMessage::Heartbeat` (or any other message).
        let mut connected = false;
        let mut last_rx = Instant::now();

        // Send the current state when the session starts.
        if self.send_snapshot(layer, indicator_state).await.is_err() {
            return;
        }

        #[cfg(feature = "dfu_split")]
        self.check_firmware_update().await;

        loop {
            // Use select_biased_with_feature to handle feature-gated subscriber arms
            let next_event_to_peri = async {
                crate::select_biased_with_feature! {
                    e = indicator_sub.next_event().fuse() => SplitMessage::KeyboardIndicator(e.0.into_bits()),
                    e = layer_sub.next_event().fuse() => SplitMessage::Layer(e.0),
                    e = indicator_state_sub.next_event().fuse() => SplitMessage::IndicatorState(e),
                    e = connection_sub.next_event().fuse() => SplitMessage::ConnectionStatus(e.0),
                    with_feature("_ble"): _ = clear_peer_sub.next_event().fuse() => {
                        #[cfg(feature = "storage")]
                        {
                            use {crate::split::ble::PeerAddress, crate::storage::{StorageItem, store_unchecked}};
                            store_unchecked(StorageItem::PeerAddress(PeerAddress::new(self.id as u8, false, [0; 6]))).await;
                        }
                        SplitMessage::ClearPeer
                    },
                    e = sleep_sub.next_event().fuse() => SplitMessage::SleepState(e.0),
                    with_feature("display"): e = wpm_sub.next_event().fuse() => SplitMessage::Wpm(e.0),
                    with_feature("display"): e = modifier_sub.next_event().fuse() => SplitMessage::Modifier(e.modifier.into_bits()),
                }
            };

            #[cfg(feature = "dfu_split")]
            let event_or_signal = select(next_event_to_peri, dfu_sub.next_message_pure()).fuse();
            #[cfg(not(feature = "dfu_split"))]
            let event_or_signal = next_event_to_peri;

            match select(with_deadline(last_rx + PERIPHERAL_TIMEOUT, self.transceiver.read()), event_or_signal).await {
                Either::First(Err(_timeout)) => {
                    if connected {
                        connected = false;
                        set_peripheral_connected(self.id, false);
                        self.release_held_keys().await;
                    }
                    last_rx = Instant::now();
                }
                Either::First(Ok(read_result)) => {
                    // Only well-formed messages count: a floating RX line produces read errors.
                    if read_result.is_ok() {
                        last_rx = Instant::now();
                        // The peripheral rebooted, maybe too fast for the timeout to notice.
                        let rebooted = matches!(read_result, Ok(SplitMessage::Hello));
                        if rebooted {
                            self.release_held_keys().await;
                        }
                        if !connected || rebooted {
                            connected = true;
                            set_peripheral_connected(self.id, true);
                            if self.send_snapshot(layer, indicator_state).await.is_err() {
                                return;
                            }
                        }
                    }
                    match read_result {
                    #[cfg(feature = "dfu_split")]
                    Ok(SplitMessage::FirmwareHashResponse(hash)) => {
                        self.handle_proactive_hash(hash).await;
                    }
                    Ok(split_message) => self.process_peripheral_message(split_message).await,
                    Err(e) => error!("Peripheral message read error: {:?}", e),
                    }
                }
                #[cfg(feature = "dfu_split")]
                Either::Second(Either::First(msg)) => {
                    remember(&msg, &mut layer, &mut indicator_state);
                    if self.send(&msg).await.is_err() {
                        return;
                    }
                }
                #[cfg(feature = "dfu_split")]
                Either::Second(Either::Second(cmd_event)) => {
                    self.handle_dfu_event(cmd_event).await;
                }
                #[cfg(not(feature = "dfu_split"))]
                Either::Second(msg) => {
                    remember(&msg, &mut layer, &mut indicator_state);
                    if self.send(&msg).await.is_err() {
                        return;
                    }
                }
            }
        }
    }

    /// Send the full central state to the peripheral.
    async fn send_snapshot(&mut self, layer: u8, indicator_state: crate::event::IndicatorStateEvent) -> Result<(), ()> {
        for message in [
            SplitMessage::ConnectionStatus(crate::state::current_connection_status()),
            SplitMessage::KeyboardIndicator(crate::keyboard::current_led_indicator().into_bits()),
            SplitMessage::SleepState(crate::state::current_sleep_state()),
            SplitMessage::Layer(layer),
            SplitMessage::IndicatorState(indicator_state),
        ] {
            self.send(&message).await?;
        }
        Ok(())
    }

    /// Release every key the peripheral still holds: it can no longer send the releases itself.
    async fn release_held_keys(&mut self) {
        for pos in core::mem::take(&mut self.held_keys) {
            publish_event_async(KeyboardEvent::key(pos.row, pos.col, false)).await;
        }
    }

    /// Process a single message from the peripheral.
    async fn process_peripheral_message(&mut self, split_message: SplitMessage) {
        trace!("Got message from peripheral: {:?}", split_message);
        match split_message {
            SplitMessage::Key(e) => match e.source {
                KeyboardEventSource::Key(key_pos) => {
                    // Verify the row/col
                    if key_pos.row >= self.matrix_config.rows || key_pos.col >= self.matrix_config.cols {
                        error!("Invalid peripheral row/col: {} {}", key_pos.row, key_pos.col);
                        return;
                    }
                    let pos = KeyPos {
                        row: key_pos.row + self.matrix_config.row_offset,
                        col: key_pos.col + self.matrix_config.col_offset,
                    };
                    let held = self.held_keys.iter().position(|k| *k == pos);
                    match (e.pressed, held) {
                        (true, None) if self.held_keys.push(pos).is_ok() => {}
                        (false, Some(i)) => {
                            self.held_keys.remove(i);
                        }
                        // Already in that state, e.g. released here during a link dropout.
                        _ => return,
                    }
                    publish_event_async(KeyboardEvent::key(pos.row, pos.col, e.pressed)).await;
                }
                _ => publish_event_async(e).await,
            },
            // Non-key events are drop-on-full to keep the split read loop responsive.
            SplitMessage::Pointing(e) => publish_event(e),
            #[cfg(feature = "_ble")]
            SplitMessage::BatteryStatus(state) => set_peripheral_battery(self.id, state.0),
            #[cfg(feature = "dfu_split")]
            SplitMessage::FirmwareHashResponse(hash) => {
                info!("dfu_split: stale hash response ({:#x}) in event loop", hash);
            }
            #[cfg(feature = "dfu_split")]
            SplitMessage::FirmwareChunkAck { offset, crc: _ } => {
                info!("dfu_split: stale chunk ack (offset {}) in event loop, ignoring", offset);
            }
            #[cfg(feature = "dfu_split")]
            SplitMessage::FirmwareUpdateConfirm => {
                info!("dfu_split: stale update confirm in event loop, ignoring");
            }
            SplitMessage::Heartbeat | SplitMessage::Hello => {}
            _ => warn!("{:?} should not come from peripheral", split_message),
        }
    }
}

/// Cache the state the snapshot resends after a peripheral reconnect.
fn remember(msg: &SplitMessage, layer: &mut u8, indicator_state: &mut crate::event::IndicatorStateEvent) {
    match msg {
        SplitMessage::Layer(l) => *layer = *l,
        SplitMessage::IndicatorState(s) => *indicator_state = *s,
        _ => {}
    }
}

#[cfg(all(test, not(feature = "_ble"), not(feature = "dfu_split")))]
mod reconnect_tests {
    use std::cell::RefCell;
    use std::vec::Vec;

    use embassy_sync::blocking_mutex::raw::NoopRawMutex;
    use embassy_sync::channel::Channel;
    use embassy_time::{Duration, Timer};

    use super::*;
    use crate::event::{IndicatorStateEvent, LayerChangeEvent};
    use crate::split::peripheral::SplitPeripheral;
    use crate::test_support::test_block_on;

    /// One end of the link: `rx` is scripted by the test, `tx` records what was sent.
    struct Link {
        rx: Channel<NoopRawMutex, SplitMessage, 16>,
        tx: RefCell<Vec<SplitMessage>>,
    }

    impl Link {
        fn new() -> Self {
            Self {
                rx: Channel::new(),
                tx: RefCell::new(Vec::new()),
            }
        }
    }

    impl SplitReader for &Link {
        async fn read(&mut self) -> Result<SplitMessage, SplitDriverError> {
            Ok(self.rx.receive().await)
        }
    }

    impl SplitWriter for &Link {
        async fn write(&mut self, message: &SplitMessage) -> Result<usize, SplitDriverError> {
            self.tx.borrow_mut().push(*message);
            Ok(1)
        }
    }

    fn key(row: u8, col: u8, pressed: bool) -> SplitMessage {
        SplitMessage::Key(KeyboardEvent::key(row, col, pressed))
    }

    /// Run a central manager (right half at columns 6-11) while `script` drives the link, and
    /// return the key events it published as `(row, col, pressed)`.
    fn run_central(link: &Link, script: impl Future<Output = ()>) -> Vec<(u8, u8, bool)> {
        let config = PeripheralMatrixConfig { rows: 5, cols: 6, row_offset: 0, col_offset: 6 };
        let mut keys = Vec::new();
        test_block_on(async {
            let mut sub = KeyboardEvent::subscriber();
            let collect = async {
                loop {
                    let e = sub.next_message_pure().await;
                    if let KeyboardEventSource::Key(p) = e.source {
                        keys.push((p.row, p.col, e.pressed));
                    }
                }
            };
            select(select(PeripheralManager::new(link, 0, config).run(), collect), script).await;
        });
        keys
    }

    #[test]
    fn disconnect_releases_only_the_keys_still_held() {
        let link = Link::new();
        let keys = run_central(&link, async {
            link.rx.send(SplitMessage::Hello).await;
            link.rx.send(key(2, 1, true)).await;
            link.rx.send(key(1, 0, true)).await;
            link.rx.send(key(1, 0, false)).await;
            Timer::after_secs(4).await;
            assert!(!current_peripheral_connected(0));
        });
        assert_eq!(keys, [(2, 7, true), (1, 6, true), (1, 6, false), (2, 7, false)]);
    }

    #[test]
    fn release_after_a_dropout_is_not_repeated() {
        let link = Link::new();
        let keys = run_central(&link, async {
            link.rx.send(key(2, 1, true)).await;
            Timer::after_secs(4).await;
            link.rx.send(SplitMessage::Heartbeat).await;
            link.rx.send(key(2, 1, false)).await;
            link.rx.send(key(2, 1, true)).await;
            link.rx.send(key(2, 1, false)).await;
            Timer::after_millis(10).await;
        });
        assert_eq!(keys, [(2, 7, true), (2, 7, false), (2, 7, true), (2, 7, false)]);
    }

    #[test]
    fn heartbeats_keep_a_held_key_down() {
        let link = Link::new();
        let keys = run_central(&link, async {
            link.rx.send(key(2, 1, true)).await;
            for _ in 0..10 {
                Timer::after_millis(500).await;
                link.rx.send(SplitMessage::Heartbeat).await;
            }
            Timer::after_millis(10).await;
        });
        assert_eq!(keys, [(2, 7, true)]);
    }

    #[test]
    fn fast_reboot_releases_keys_and_resends_state() {
        let link = Link::new();
        let keys = run_central(&link, async {
            link.rx.send(SplitMessage::Hello).await;
            link.rx.send(key(2, 1, true)).await;
            Timer::after_millis(10).await;
            publish_event(LayerChangeEvent::new(2));
            let state = IndicatorStateEvent { caps_word: true, ..Default::default() };
            publish_event(state);
            Timer::after_millis(10).await;
            link.tx.borrow_mut().clear();

            link.rx.send(SplitMessage::Hello).await;
            Timer::after_millis(10).await;
            assert!(current_peripheral_connected(0));
            let sent = link.tx.borrow();
            assert!(matches!(sent[0], SplitMessage::ConnectionStatus(_)));
            assert!(sent.iter().any(|m| matches!(m, SplitMessage::KeyboardIndicator(_))));
            assert!(sent.iter().any(|m| matches!(m, SplitMessage::Layer(2))));
            assert!(sent.iter().any(|m| matches!(m, SplitMessage::IndicatorState(s) if *s == state)));
        });
        assert_eq!(keys, [(2, 7, true), (2, 7, false)]);
    }

    /// Hellos and heartbeats a peripheral sends in 4 s, with the central answering at `answer`.
    fn peripheral_pings(answer: Option<Duration>) -> (usize, usize) {
        let link = Link::new();
        test_block_on(async {
            let mut peripheral = SplitPeripheral::new(&link);
            let script = async {
                if let Some(at) = answer {
                    Timer::after(at).await;
                    link.rx.send(SplitMessage::ConnectionStatus(Default::default())).await;
                }
                Timer::after(Duration::from_millis(4100) - answer.unwrap_or(Duration::from_ticks(0))).await;
            };
            select(peripheral.run(), script).await;
        });
        let tx = link.tx.borrow();
        assert!(matches!(tx[0], SplitMessage::Hello));
        let hello = tx.iter().filter(|m| matches!(m, SplitMessage::Hello)).count();
        (hello, tx.len() - hello)
    }

    #[test]
    fn peripheral_says_hello_until_answered() {
        assert_eq!(peripheral_pings(Some(Duration::from_millis(10))), (1, 8));
        assert_eq!(peripheral_pings(Some(Duration::from_millis(700))), (2, 7));
        assert_eq!(peripheral_pings(None), (crate::split::HELLO_ATTEMPTS as usize, 5));
    }
}
