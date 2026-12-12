// StarfishMediaAPIs minimal bindings for hardware video/audio decoding
// These map to the webOS Starfish media pipeline

#ifdef __cplusplus
extern "C" {
#endif

// Media player handle
typedef void* StarfishMediaPlayer;

// Initialize media player
StarfishMediaPlayer StarfishMediaPlayer_Create(const char* mime_type);

// Destroy media player
void StarfishMediaPlayer_Destroy(StarfishMediaPlayer player);

// Set data source (URL or file path)
int StarfishMediaPlayer_SetDataSource(StarfishMediaPlayer player, const char* url);

// Prepare async
int StarfishMediaPlayer_PrepareAsync(StarfishMediaPlayer player);

// Start playback
int StarfishMediaPlayer_Start(StarfishMediaPlayer player);

// Pause playback
int StarfishMediaPlayer_Pause(StarfishMediaPlayer player);

// Stop playback
int StarfishMediaPlayer_Stop(StarfishMediaPlayer player);

// Seek to position (milliseconds)
int StarfishMediaPlayer_SeekTo(StarfishMediaPlayer player, long long msec);

// Get current position (milliseconds)
long long StarfishMediaPlayer_GetCurrentPosition(StarfishMediaPlayer player);

// Get duration (milliseconds)
long long StarfishMediaPlayer_GetDuration(StarfishMediaPlayer player);

// Set volume (0.0 - 1.0)
int StarfishMediaPlayer_SetVolume(StarfishMediaPlayer player, float volume);

// Set audio stream type
int StarfishMediaPlayer_SetAudioStreamType(StarfishMediaPlayer player, int stream_type);

// Set video surface (EGL surface for video output)
int StarfishMediaPlayer_SetVideoSurface(StarfishMediaPlayer player, void* egl_surface);

// Register callback for media events
typedef void (*StarfishMediaCallback)(int event, void* user_data);
void StarfishMediaPlayer_SetCallback(StarfishMediaPlayer player, StarfishMediaCallback cb, void* user_data);

// Media events
#define STARFISH_EVENT_PREPARED       1
#define STARFISH_EVENT_COMPLETION     2
#define STARFISH_EVENT_ERROR          3
#define STARFISH_EVENT_BUFFERING_START 4
#define STARFISH_EVENT_BUFFERING_END   5
#define STARFISH_EVENT_SEEK_COMPLETE   6
#define STARFISH_EVENT_VIDEO_SIZE_CHANGED 7

// Audio focus
int StarfishAudioFocus_Request(int stream_type);
int StarfishAudioFocus_Abandon(int stream_type);

// DRM support
int StarfishMediaPlayer_SetDrmConfig(StarfishMediaPlayer player, const char* drm_scheme, const char* license_url, const char* custom_data);

#ifdef __cplusplus
}
#endif