// Trusted SDL endpoint for fixed-size I420 and PCM only. All calls are on
// the presenter's main thread. The bottom 24 pixels belong to the host.
#include <SDL3/SDL.h>
#include <string.h>

static SDL_Window *window;
static SDL_Renderer *renderer;
static SDL_Texture *picture;
static SDL_AudioStream *audio;

int display_init(int headless) {
    if (headless &&
        (!SDL_SetHintWithPriority(SDL_HINT_VIDEO_DRIVER, "dummy", SDL_HINT_OVERRIDE) ||
         !SDL_SetHintWithPriority(SDL_HINT_AUDIO_DRIVER, "dummy", SDL_HINT_OVERRIDE)))
        return -1;
    if (!SDL_Init(SDL_INIT_VIDEO | SDL_INIT_AUDIO))
        return -1;
    const char *video = SDL_GetCurrentVideoDriver();
    const char *sound = SDL_GetCurrentAudioDriver();
    if (!video || !sound || (!headless &&
        (!strcmp(video, "dummy") || !strcmp(video, "offscreen") ||
         !strcmp(sound, "dummy") || !strcmp(sound, "disk"))))
        return -1;
    window = SDL_CreateWindow("TN | Local playback", 640, 384, 0);
    if (!window || !(renderer = SDL_CreateRenderer(window, "software")))
        return -1;
    picture = SDL_CreateTexture(renderer, SDL_PIXELFORMAT_IYUV, SDL_TEXTUREACCESS_STREAMING, 320, 180);
    SDL_AudioSpec spec = {.format = SDL_AUDIO_S16LE, .channels = 1, .freq = 48000};
    audio = SDL_OpenAudioDeviceStream(SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK, &spec, NULL, NULL);
    return picture && audio ? 0 : -1;
}

void display_test_close(void) {
    SDL_Event event = { .type = SDL_EVENT_WINDOW_CLOSE_REQUESTED };
    SDL_PushEvent(&event);
}

int display_closed(void) {
    SDL_Event event;
    while (SDL_PollEvent(&event)) {
        if (event.type == SDL_EVENT_QUIT || event.type == SDL_EVENT_WINDOW_CLOSE_REQUESTED ||
            (event.type == SDL_EVENT_KEY_DOWN && (event.key.key == SDLK_Q || event.key.key == SDLK_ESCAPE)))
            return 1;
    }
    return 0;
}

int display_pause(int pause) {
    return (pause ? SDL_PauseAudioStreamDevice(audio) : SDL_ResumeAudioStreamDevice(audio)) ? 0 : -1;
}

int display_queued(void) {
    return SDL_GetAudioStreamQueued(audio);
}

int display_sound(const unsigned char *pcm) {
    return SDL_PutAudioStreamData(audio, pcm, 3840) ? 0 : -1;
}

int display_frame(const unsigned char *yuv, unsigned seconds, int paused) {
    SDL_FRect area = {0, 0, 640, 360};
    if (yuv && !SDL_UpdateYUVTexture(picture, NULL, yuv, 320, yuv + 57600, 160, yuv + 72000, 160))
        return -1;
    return SDL_SetRenderDrawColor(renderer, 14, 21, 30, 255) && SDL_RenderClear(renderer) &&
        SDL_RenderTexture(renderer, picture, NULL, &area) &&
        SDL_SetRenderDrawColor(renderer, 222, 237, 239, 255) &&
        SDL_RenderDebugTextFormat(renderer, 12, 368, "TN   %s    %02u:%02u    Q close",
                                  paused ? "Paused" : "Playing", seconds / 60, seconds % 60) &&
        SDL_RenderPresent(renderer) ? 0 : -1;
}

void display_quit(void) {
    if (audio)
        SDL_DestroyAudioStream(audio);
    SDL_DestroyTexture(picture);
    SDL_DestroyRenderer(renderer);
    SDL_DestroyWindow(window);
    SDL_Quit();
}

// A photo needs no sound device. Only the fixed RGB plane crosses into SDL.
int display_photo(int headless, const unsigned char *rgb, int w, int h) {
    if (w < 1 || h < 1 || w > 960 || h > 720)
        return -1;
    if (headless && !SDL_SetHintWithPriority(SDL_HINT_VIDEO_DRIVER, "dummy", SDL_HINT_OVERRIDE))
        return -1;
    if (!SDL_Init(SDL_INIT_VIDEO))
        return -1;
    const char *video = SDL_GetCurrentVideoDriver();
    if (!video || (!headless && (!strcmp(video, "dummy") || !strcmp(video, "offscreen"))))
        return -1;
    window = SDL_CreateWindow("TN | Photograph", 960, 744, 0);
    if (!window || !(renderer = SDL_CreateRenderer(window, "software")))
        return -1;
    picture = SDL_CreateTexture(renderer, SDL_PIXELFORMAT_RGB24, SDL_TEXTUREACCESS_STATIC, w, h);
    return picture && SDL_UpdateTexture(picture, NULL, rgb, w * 3) ? 0 : -1;
}

int display_redraw(void) {
    float w, h;
    if (!SDL_GetTextureSize(picture, &w, &h))
        return -1;
    float scale = SDL_min(960.f / w, 720.f / h);
    SDL_FRect area = {(960 - scale*w)/2, (720 - scale*h)/2, scale*w, scale*h};
    return SDL_SetRenderDrawColor(renderer, 14, 21, 30, 255) && SDL_RenderClear(renderer) &&
        SDL_RenderTexture(renderer, picture, NULL, &area) &&
        SDL_SetRenderDrawColor(renderer, 222, 237, 239, 255) &&
        SDL_RenderDebugText(renderer, 12, 728, "TN   Photograph    Q close") &&
        SDL_RenderPresent(renderer) ? 0 : -1;
}
