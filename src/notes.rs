// Call order used by ./sx1302_hal/packet_forwarder/src/lora_pkt_fwd.c.
// The caller names below are packet_forwarder functions; lgw_start() also
// performs a substantial sequence of lower-level HAL calls internally.
//
// 1. Startup/configuration: main()
//    a. lgw_version_info() - prints HAL version.
//    b. parse_SX130x_configuration() reads the SX130x JSON settings and makes
//       these configuration calls, in order:
//       - lgw_board_setconf() - board/comms/clock settings.
//       - lgw_ftime_setconf() - only if fine_timestamp.enable is true. For
//         TDOA, configure this as enabled and choose the intended mode.
//       - lgw_sx1261_setconf() - optional SX1261 LBT/spectral-scan config.
//       - lgw_txgain_setconf() - for each RF chain with a TX gain LUT.
//       - lgw_rxrf_setconf() - for each RF chain.
//       - lgw_demod_setconf() - when multi-SF demod configuration is present.
//       - lgw_rxif_setconf() - for configured multi-SF IF chains 0..7,
//         LoRa-standard chain 8, and FSK chain 9.
//    c. parse_gateway_configuration() and parse_debug_configuration() load
//       forwarder/network and optional debug settings (not lgw HAL calls).
//    d. lgw_gps_enable() - opens/configures GPS UART if a GPS path is set.
//    e. Board reset script runs for SPI boards (outside libloragw).
//    f. lgw_start() - starts the concentrator using the configuration above.
//    g. lgw_get_eui() - reads the concentrator EUI.
//
// 2. Inside lgw_start() (libloragw, not direct packet_forwarder calls)
//    - lgw_connect() opens the configured comms transport and checks the chip.
//    - HAL resets/configures radios, performs calibration, configures the
//      channelizer/modems, loads AGC and ARB firmware, and configures TX/RX.
//    - Fine timestamp configuration is passed into SX1302 initialization and
//      ARB startup. Verify this path and firmware/register compatibility for
//      the SX1303 port; do not assume SX1302 and SX1303 are interchangeable.
//
// 3. GPS parsing and time-reference updates: thread_gps()
//    - Parses incoming serial frames with lgw_parse_ubx() or lgw_parse_nmea().
//    - For UBX NAV-TIMEGPS, thread_gps() calls gps_process_sync():
//      1. lgw_gps_get() obtains GPS and UTC time.
//      2. lgw_get_trigcnt() reads the concentrator count latched at PPS.
//      3. lgw_gps_sync() updates the counter-to-GPS/UTC reference.
//    - For an NMEA RMC frame, thread_gps() calls gps_process_coords(), which
//      calls lgw_gps_get() to obtain position.
//
// 4. Receive and upstream forwarding: thread_up()
//    1. lgw_receive() fetches packet data and metadata.
//    2. Each packet's coarse count_us is serialized as "tmst".
//    3. If ftime_received is true, the packet's fine timestamp ftime is
//       serialized as "ftime"; preserve both for TDOA.
//    4. If the GPS reference is valid, lgw_cnt2utc() and lgw_cnt2gps()
//       convert count_us to absolute packet time.
//    5. thread_up() formats and sends the upstream PUSH_DATA datagram.
//
// 5. Downlink scheduling: thread_down() then thread_jit()
//    - thread_down() parses server downlinks. For a GPS-timed downlink it calls
//      lgw_gps2cnt() to convert GPS time to concentrator count_us.
//    - For class A/B/C downlinks, thread_down() calls lgw_get_instcnt() and
//      jit_enqueue() to schedule/collision-check the packet.
//    - For beacons, thread_down() calls lgw_gps2cnt() for beacon time, then
//      lgw_get_instcnt() and jit_enqueue().
//    - jit_enqueue() (in jitqueue.c) calls lgw_time_on_air() for downlink
//      timing/collision windows.
//    - thread_jit() repeatedly calls lgw_get_instcnt(), checks
//      lgw_status(..., TX_STATUS, ...), and calls lgw_send() when a queued
//      packet is ready. Spectral-scan builds may also call
//      lgw_spectral_scan_abort() before sending.
//
// 6. Status/maintenance: main() and optional worker threads
//    - main() calls lgw_get_instcnt() and lgw_get_trigcnt() for status reports,
//      and lgw_get_temperature() for temperature reporting.
//    - thread_spectral_scan() optionally calls lgw_status(),
//      lgw_spectral_scan_start(), lgw_spectral_scan_get_status(), and
//      lgw_spectral_scan_get_results(). These are not required for the basic
//      RX/TX + TDOA path.
//
// 7. Shutdown: main()
//    - lgw_gps_disable() closes GPS UART if it was enabled.
//    - lgw_stop() shuts down the concentrator. Internally it calls
//      lgw_abort_tx() for each RF chain and lgw_disconnect().
//
// Key direct call sites in the example:
// - parse_SX130x_configuration(): lgw_board_setconf, lgw_ftime_setconf,
//   lgw_sx1261_setconf, lgw_txgain_setconf, lgw_rxrf_setconf,
//   lgw_demod_setconf, lgw_rxif_setconf.
// - main(): lgw_version_info, lgw_gps_enable, lgw_start, lgw_get_eui,
//   lgw_get_instcnt, lgw_get_trigcnt, lgw_get_temperature, lgw_gps_disable,
//   lgw_stop.
// - thread_gps(): lgw_parse_ubx, lgw_parse_nmea.
// - gps_process_sync(): lgw_gps_get, lgw_get_trigcnt, lgw_gps_sync.
// - gps_process_coords(): lgw_gps_get.
// - thread_up(): lgw_receive, lgw_cnt2utc, lgw_cnt2gps.
// - thread_down(): lgw_gps2cnt, lgw_get_instcnt.
// - thread_jit(): lgw_get_instcnt, lgw_status, lgw_send.
// - jit_enqueue() in jitqueue.c: lgw_time_on_air.
