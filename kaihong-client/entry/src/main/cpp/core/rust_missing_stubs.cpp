// Compatibility stubs for Rust core symbols added in newer UI code but absent
// from the prebuilt librustdesk_core.a in the repository.
#include <cstdlib>
#include <cstring>
#include <cstdint>

extern "C" {
int rust_get_frame_rate_cap(void) { return 60; }
int rust_set_frame_rate(int, int) { return 0; }
int rust_set_prefer_h265(int, int) { return 0; }
int rust_set_codec_preference(int) { return 0; }
int rust_get_peer_codec_caps(void) { return 0; }
int rust_get_prefer_h265(void) { return 0; }
int rust_set_stream_quality(int, int) { return 0; }
int rust_set_audio_sample_rate(int) { return 0; }
int rust_request_display_resolution(int, int) { return 0; }
int rust_send_gamepad_event(int, int, int, int, int, int, int, int, int) { return 0; }
int rust_switch_display_with_resolution(int, int, int) { return 0; }
int rust_toggle_virtual_display(int, int) { return 0; }
char* rust_get_peer_platform(void) { return strdup("ohos"); }
char* rust_get_displays_json(void) { return strdup("[]"); }
}
