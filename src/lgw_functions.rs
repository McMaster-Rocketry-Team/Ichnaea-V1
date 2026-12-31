//! Reference for the libloragw functions called by the packet-forwarder
//! example. This file documents the existing C API; the signatures below are
//! C signatures, not Rust declarations. Definitions are in the paths shown.
//!
//! The C API uses integer status codes (`LGW_HAL_SUCCESS`/`LGW_HAL_ERROR` or
//! `LGW_GPS_SUCCESS`/`LGW_GPS_ERROR`). Output parameters are written through
//! pointers. For an STM32 Rust port, translate these to typed values and
//! `Result`s rather than copying the C ABI literally.
//!
//! ## Configuration (`loragw_hal.c`, declarations in `loragw_hal.h`)
//!
//! `int lgw_board_setconf(struct lgw_conf_board_s *conf);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! Copies board-level configuration into the HAL context: public-network
//! sync-word setting, RF clock-source chain, full-duplex setting, transport
//! type, and transport path. Must be called before `lgw_start()`.
//!
//! `int lgw_ftime_setconf(struct lgw_conf_ftime_s *conf);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! Stores whether fine timestamping is enabled and its mode. The modes in
//! `loragw_hal.h` are `LGW_FTIME_MODE_HIGH_CAPACITY` (SF5-SF10) and
//! `LGW_FTIME_MODE_ALL_SF` (SF5-SF12). `lgw_start()` passes this configuration
//! into SX1302 initialization and ARB firmware startup. For TDOA, the example
//! configuration must enable this feature, and the port must preserve the
//! received packet's `ftime_received` and `ftime` fields. `ftime` is a
//! `uint32_t` nanosecond value since the last PPS.
//!
//! `int lgw_sx1261_setconf(struct lgw_conf_sx1261_s *conf);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! Stores optional SX1261 settings used for Listen-Before-Talk and spectral
//! scan, including enable, SPI path, RSSI offset, and LBT channel configuration.
//! Not needed for the stated basic RX/TX + TDOA scope.
//!
//! `int lgw_txgain_setconf(uint8_t rf_chain, struct lgw_tx_gain_lut_s *conf);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! Validates and stores a transmit-gain lookup table for one RF chain. Each
//! entry maps requested RF power to radio/PA gain controls; SX1250 entries use
//! `pwr_idx`. The LUT size must be 1..`TX_GAIN_LUT_SIZE_MAX`.
//!
//! `int lgw_rxrf_setconf(uint8_t rf_chain, struct lgw_conf_rxrf_s *conf);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! Configures one RF chain: enabled state, center frequency, RSSI correction
//! and temperature-compensation coefficients, radio type (SX1250 here), TX
//! enable, and SX1250 single/differential input mode.
//!
//! `int lgw_demod_setconf(struct lgw_conf_demod_s *conf);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! Stores the multi-SF demodulator spreading-factor enable bitmask.
//!
//! `int lgw_rxif_setconf(uint8_t if_chain, struct lgw_conf_rxif_s *conf);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! Configures or disables one IF/modem chain, including its associated RF
//! chain, frequency offset, bandwidth, data rate, and applicable LoRa-standard
//! or FSK parameters. Forwarder convention: multi-SF IFs 0..7, LoRa standard
//! IF 8, FSK IF 9.
//!
//! `int lgw_debug_setconf(struct lgw_conf_debug_s *conf);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! Stores optional debug reference-payload IDs and a debug log filename. This
//! is diagnostic configuration, not part of radio operation.
//!
//! ## Concentrator lifecycle, RX/TX, and status
//! (`loragw_hal.c`, declarations in `loragw_hal.h`)
//!
//! `int lgw_start(void);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! Opens the concentrator connection, initializes GPIO/register state,
//! calibrates and configures enabled radios, sets up channelizers and modems,
//! loads and starts AGC/ARB firmware, applies the fine timestamp setting, and
//! configures the TX path. It must follow the configuration calls. This
//! implementation is SX1302-specific; verify SX1303 register and firmware
//! compatibility before porting it.
//!
//! `int lgw_connect(const lgw_com_type_t com_type, const char *com_path);`
//! Definition: `sx1302_hal/libloragw/src/loragw_reg.c`.
//! Opens the SPI/USB communication transport and reads the concentrator chip
//! version register. Called internally by `lgw_start()`.
//!
//! `int lgw_receive(uint8_t max_pkt, struct lgw_pkt_rx_s *pkt_data);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! Fetches and parses up to `max_pkt` packets into the caller's packet array,
//! updates the concentrator counter, and applies configured RSSI offsets and
//! temperature compensation. Returns the packet count, 0 if none are ready, or
//! `LGW_HAL_ERROR`. RX packet records include `count_us` (coarse 1-us counter),
//! `ftime_received`, and `ftime` (fine time in ns since PPS), plus payload and
//! radio metadata.
//!
//! `int lgw_send(struct lgw_pkt_tx_s *pkt_data);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! Validates the TX packet and submits it to the concentrator for immediate,
//! timestamped, or PPS-triggered transmission according to `tx_mode` and
//! `count_us`. Frequency, RF chain, modulation, power, coding parameters, and
//! payload are supplied in `pkt_data`. Returns a HAL status; when LBT is
//! enabled it can also return `LGW_LBT_NOT_ALLOWED`.
//!
//! `int lgw_status(uint8_t rf_chain, uint8_t select, uint8_t *code);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! Writes the requested RF chain's TX or RX state to `*code` (`TX_STATUS` or
//! `RX_STATUS`); used by the forwarder to avoid transmitting while TX is
//! already emitting.
//!
//! `int lgw_abort_tx(uint8_t rf_chain);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! Aborts scheduled or active transmission on the selected RF chain. Called
//! internally by `lgw_stop()` for each RF chain.
//!
//! `int lgw_stop(void);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! If started, aborts TX on both RF chains, closes optional resources, calls
//! `lgw_disconnect()`, and clears the started state.
//!
//! `int lgw_disconnect(void);`
//! Definition: `sx1302_hal/libloragw/src/loragw_reg.c`.
//! Closes the concentrator communication transport. Called internally by
//! `lgw_stop()`.
//!
//! `int lgw_get_instcnt(uint32_t *inst_cnt_us);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! Writes the current concentrator timestamp counter to `*inst_cnt_us`, in
//! microseconds. The forwarder uses it to time JIT queue operations.
//!
//! `int lgw_get_trigcnt(uint32_t *trig_cnt_us);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! Writes the counter value latched by the latest trigger event (normally PPS)
//! to `*trig_cnt_us`. GPS synchronization uses this value as a counter/time
//! reference.
//!
//! `int lgw_get_eui(uint64_t *eui);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! Reads the concentrator EUI and writes it to `*eui`.
//!
//! `int lgw_get_temperature(float *temperature);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! Reads the concentrator/board temperature through the configured transport
//! or temperature sensor and writes degrees Celsius to `*temperature`. The
//! current HAL's SPI route uses Linux I2C support, which needs a board-specific
//! STM32 implementation or omission if unused.
//!
//! `const char *lgw_version_info(void);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! Returns a pointer to a static human-readable version/options string.
//!
//! `uint32_t lgw_time_on_air(const struct lgw_pkt_tx_s *packet);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! Calculates packet time-on-air in milliseconds for LoRa or FSK. `jit_enqueue()`
//! in `packet_forwarder/src/jitqueue.c` uses this duration when calculating
//! transmit collision windows. Unsupported modulation or a null packet yields
//! 0.
//!
//! ## GPS parsing and counter/time conversion
//! (`loragw_gps.c`, declarations in `loragw_gps.h`)
//!
//! `int lgw_gps_enable(char *tty_path, char *gps_family, speed_t target_brate, int *fd_ptr);`
//! Definition: `sx1302_hal/libloragw/src/loragw_gps.c`.
//! Opens and configures the GPS serial port, sets raw serial parameters, asks
//! the u-blox module to output NAV-TIMEGPS, initializes parser state, and
//! returns the serial file descriptor through `fd_ptr`. Uses POSIX TTY APIs;
//! replace with the STM32 UART driver in the port.
//!
//! `int lgw_gps_disable(int fd);`
//! Definition: `sx1302_hal/libloragw/src/loragw_gps.c`.
//! Restores the saved serial settings and closes the GPS file descriptor.
//!
//! `enum gps_msg lgw_parse_ubx(const char *serial_buff, size_t buff_size, size_t *msg_size);`
//! Definition: `sx1302_hal/libloragw/src/loragw_gps.c`.
//! Parses a UBX binary message from the supplied byte buffer, updates the
//! module's shared GPS solution, returns the parsed message kind, and writes
//! consumed frame length to `*msg_size`.
//!
//! `enum gps_msg lgw_parse_nmea(const char *serial_buff, int buff_size);`
//! Definition: `sx1302_hal/libloragw/src/loragw_gps.c`.
//! Parses a NMEA sentence and updates the module's shared GPS time/position
//! solution. Return value indicates message kind or invalid/incomplete input.
//!
//! `int lgw_gps_get(struct timespec *utc, struct timespec *gps_time, struct coord_s *loc, struct coord_s *err);`
//! Definition: `sx1302_hal/libloragw/src/loragw_gps.c`.
//! Copies requested values from the GPS parser's shared solution: UTC time,
//! GPS time, coordinates, and/or coordinate error. Pass null for outputs not
//! needed.
//!
//! `int lgw_gps_sync(struct tref *ref, uint32_t count_us, struct timespec utc, struct timespec gps_time);`
//! Definition: `sx1302_hal/libloragw/src/loragw_gps.c`.
//! Updates `ref` with a paired concentrator count and GPS/UTC time, and tracks
//! clock error. This reference supports conversion between counter and absolute
//! time.
//!
//! `int lgw_cnt2utc(struct tref ref, uint32_t count_us, struct timespec *utc);`
//! Definition: `sx1302_hal/libloragw/src/loragw_gps.c`.
//! Converts a concentrator counter value to UTC using `ref`, writing the
//! nanosecond-resolution result to `*utc`.
//!
//! `int lgw_cnt2gps(struct tref ref, uint32_t count_us, struct timespec *gps_time);`
//! Definition: `sx1302_hal/libloragw/src/loragw_gps.c`.
//! Converts a concentrator counter value to GPS time using `ref`, writing the
//! nanosecond-resolution result to `*gps_time`.
//!
//! `int lgw_gps2cnt(struct tref ref, struct timespec gps_time, uint32_t *count_us);`
//! Definition: `sx1302_hal/libloragw/src/loragw_gps.c`.
//! Converts GPS time to the matching concentrator counter value and writes it
//! to `*count_us`; used to schedule GPS-timed downlinks and beacons.
//!
//! ## Optional SX1261 spectral-scan API
//! (`loragw_hal.c`, declarations in `loragw_hal.h`)
//!
//! `int lgw_spectral_scan_start(uint32_t freq_hz, uint16_t nb_scan);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! Configures the optional SX1261 receiver for 125-kHz bandwidth at
//! `freq_hz` and starts the requested number of scan measurements.
//!
//! `int lgw_spectral_scan_get_status(lgw_spectral_scan_status_t *status);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! Writes the current scan state (ongoing, aborted, completed, etc.) through
//! `status`.
//!
//! `int lgw_spectral_scan_get_results(int16_t levels_dbm[static LGW_SPECTRAL_SCAN_RESULT_SIZE], uint16_t results[static LGW_SPECTRAL_SCAN_RESULT_SIZE]);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! Writes arrays of RSSI levels in dBm and measured counts/results for the
//! fixed spectral-scan result size.
//!
//! `int lgw_spectral_scan_abort(void);`
//! Definition: `sx1302_hal/libloragw/src/loragw_hal.c`.
//! Aborts the active SX1261 spectral scan. In the example it is conditionally
//! called by `thread_jit()` before a downlink is sent.
