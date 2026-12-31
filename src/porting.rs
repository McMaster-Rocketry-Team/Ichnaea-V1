//! Porting inventory for the MCU implementation of the SX1302 HAL.
//! This documents C functions and platform services to reimplement in Rust;
//! it is not a set of Rust declarations or a direct C-ABI binding.
//!
//! Scope: the core receive/transmit path with PPS/fine-timestamp support for
//! TDOA, based on the packet-forwarder call flow in `notes.rs`. The network
//! packet forwarder itself is outside this HAL port.
//!
//! ## Application-facing HAL functions
//!
//! These functions form the main Rust-side API. Translate C status codes and
//! pointer output parameters to Rust `Result` values and typed packet/config
//! structures.
//!
//! - `lgw_board_setconf()` - set communication interface, clock source,
//!   sync-word, and board settings before startup.
//! - `lgw_ftime_setconf()` - enable and select fine timestamp mode for TDOA.
//! - `lgw_txgain_setconf()` - load the transmit gain table for each RF chain.
//! - `lgw_rxrf_setconf()` - configure each enabled RF chain.
//! - `lgw_demod_setconf()` - configure the multi-SF demodulator.
//! - `lgw_rxif_setconf()` - configure the enabled IF/modem chains.
//! - `lgw_start()` / `lgw_stop()` - start and stop the concentrator.
//! - `lgw_receive()` - fetch packets and preserve payload, `count_us`,
//!   `ftime_received`, `ftime`, and radio metadata.
//! - `lgw_send()` - submit immediate or timestamped downlink packets.
//! - `lgw_status()` - read TX/RX state where needed by the scheduler.
//! - `lgw_get_instcnt()` - read current concentrator time for TX scheduling.
//! - `lgw_get_trigcnt()` - read the counter latched at PPS for synchronization.
//! - `lgw_time_on_air()` - calculate packet duration for scheduling windows.
//!
//! ## Required internal HAL and hardware functions
//!
//! Porting the public functions above also requires their hardware-facing
//! implementation. In particular, `lgw_start()` in `loragw_hal.c` performs
//! this sequence and each operation must be implemented or replaced:
//!
//! 1. `lgw_connect()` verifies communication with the concentrator.
//! 2. `sx1302_set_gpio()` resets/configures the chip GPIO state.
//! 3. `sx1302_radio_calibrate()` calibrates the RF chains.
//! 4. `sx1302_radio_reset()`, `sx1250_setup()` (or SX125x equivalent),
//!    `sx1302_radio_set_mode()`, and `sx1302_radio_clock_select()` configure
//!    enabled radios and select the clock source.
//! 5. `sx1302_radio_host_ctrl()` hands radio control to AGC.
//! 6. `sx1302_init()` applies base SX1302 configuration, including fine-time
//!    setup; `sx1302_pa_lna_lut_configure()` and
//!    `sx1302_radio_fe_configure()` set up the front end.
//! 7. `sx1302_channelizer_configure()`,
//!    `sx1302_lora_correlator_configure()`,
//!    `sx1302_lora_modem_configure()`, and, if enabled, the LoRa service or
//!    FSK configuration functions configure receive modems.
//! 8. `sx1302_lora_syncword()` and `sx1302_modem_enable()` finalize RX setup.
//! 9. `sx1302_agc_load_firmware()`, `sx1302_agc_start()`,
//!    `sx1302_arb_load_firmware()`, and `sx1302_arb_start()` load and start
//!    the concentrator firmware. Include the firmware images as static data.
//!    `sx1302_arb_start()` must receive the fine timestamp configuration.
//! 10. `sx1302_tx_configure()` and `sx1302_gps_enable()` configure TX and the
//!     concentrator's PPS/GPS interface.
//!
//! Register access beneath these routines must also be ported:
//!
//! - `lgw_reg_r()`, `lgw_reg_w()`, `lgw_reg_rb()`, and `lgw_reg_wb()` for
//!   named register reads/writes and bursts.
//! - `lgw_mem_rb()` and `lgw_mem_wb()` for concentrator memory transfers,
//!   including AGC/ARB firmware loading.
//! - `lgw_com_r()`, `lgw_com_w()`, `lgw_com_rb()`, and `lgw_com_wb()` as the
//!   transport abstraction used by register access.
//! - SX1302/SX1250 SPI command and transfer logic used by the HAL.
//! - RX buffer parsing in `loragw_sx1302_rx.c` and
//!   `loragw_sx1302_timestamp` counter conversion/rollover handling used to
//!   produce packet timestamps.
//!
//! Confirm exact internal call dependencies against the selected HAL revision;
//! the sequence above describes the current `lgw_start()` path, not an
//! exhaustive symbol-by-symbol call graph.
//!
//! ## MCU platform replacements
//!
//! The C transport and peripheral backends assume a Linux host. Replace these
//! with the target MCU's HAL/board-support APIs; do not carry over Linux device
//! paths, file descriptors, or `ioctl` calls.
//!
//! - `loragw_spi.c`: replace Linux `spidev` open/ioctl/read/write with SPI
//!   peripheral transactions, chip-select control, and required bus settings.
//!   Meet the concentrator's transfer-size, ordering, and timing requirements.
//! - `loragw_aux.c` `wait_us()` / `wait_ms()`: replace POSIX
//!   `clock_nanosleep()` with a timer or delay provider. Delays must never be
//!   shorter than requested; the HAL uses them during power-up and reset.
//! - GPIO/reset handling: implement the board-specific reset and control lines
//!   expected by the board design.
//! - I2C startup: the current SPI `lgw_start()` path probes a temperature
//!   sensor using Linux I2C. Replace `i2c_linuxdev_open()` and dependent I2C
//!   calls with MCU I2C or make temperature support explicitly optional.
//! - `loragw_gps.c`: if using an external GNSS receiver, replace
//!   `lgw_gps_enable()`/`lgw_gps_disable()` POSIX TTY management with MCU UART
//!   input. The parsers `lgw_parse_ubx()` / `lgw_parse_nmea()` and time
//!   reference operations `lgw_gps_get()`, `lgw_gps_sync()`,
//!   `lgw_cnt2utc()`, `lgw_cnt2gps()`, and `lgw_gps2cnt()` are logic to port
//!   if the application needs absolute-time conversion or GPS-timed TX.
//! - Replace or gate host logging, wall-clock/time conversion, debug file
//!   output, and any dynamic allocation used by selected code. Prefer bounded
//!   buffers and fixed-size state for an MCU.
//!
//! ## TDOA-specific requirements
//!
//! - Configure fine timestamping before `lgw_start()` and preserve each RX
//!   packet's `ftime_received` flag and `ftime` value. Do not substitute the
//!   coarse `count_us` timestamp for the fine timestamp.
//! - Keep PPS input/trigger configuration and the SX1302 trigger counter
//!   behavior consistent with the chosen board.
//! - For absolute-time conversion, pair the GPS time with `lgw_get_trigcnt()`
//!   and update the reference with `lgw_gps_sync()`. Protect shared reference
//!   state if tasks/interrupt contexts access it concurrently.
//! - Validate counter rollover, PPS alignment, fine-time units, and timestamp
//!   behavior on hardware. Check SX1302 versus SX1303 register and firmware
//!   compatibility independently; this HAL implementation is SX1302-specific.
//!
//! ## Out of scope for the basic port
//!
//! - Packet-forwarder networking, JSON configuration parsing, UDP PUSH_DATA,
//!   and the Linux worker-thread/JIT queue implementation.
//! - Optional SX1261 LBT and spectral scan functions
//!   (`lgw_sx1261_setconf()`, `lgw_spectral_scan_*()`), unless required by the
//!   board or region.
//! - Debug file logging, temperature reporting, full-duplex DAC control, and
//!   optional SX125x radio support unless the selected hardware requires them.
