// One stream per process. No codec handles leave the restricted decoder.
#include <opus/opus.h>
#include <stdint.h>
#include <string.h>
#ifndef TN_COMPARE
#include <dav1d/dav1d.h>
static Dav1dContext *video;
#endif
static OpusDecoder *audio;

int prepare(void) {
#ifndef TN_COMPARE
    Dav1dSettings settings;
    dav1d_default_settings(&settings);
    settings.n_threads = settings.max_frame_delay = 1;
    settings.frame_size_limit = 320 * 180;
    settings.logger.callback = NULL;
    if (dav1d_open(&video, &settings))
        return -1;
#endif
    int err;
    audio = opus_decoder_create(48000, 1, &err);
    return audio && !err ? 0 : -1;
}

int sound(const uint8_t *packet, int len, int16_t *pcm) {
    return opus_decode(audio, packet, len, pcm, 960, 0) == 960 ? 0 : -1;
}

#ifndef TN_COMPARE
int picture(const uint8_t *packet, size_t len, uint8_t *pixels) {
    Dav1dData data = {0};
    uint8_t *buffer = dav1d_data_create(&data, len);
    if (!buffer)
        return -1;
    memcpy(buffer, packet, len);
    if (dav1d_send_data(video, &data) < 0 || data.sz)
        return -1;
    Dav1dPicture frame = {0};
    if (dav1d_get_picture(video, &frame) < 0 ||
        frame.p.w != 320 || frame.p.h != 180 || frame.p.bpc != 8 ||
        frame.p.layout != DAV1D_PIXEL_LAYOUT_I420 || frame.seq_hdr->profile != 0)
        return -1;
    for (int i = 0; i < 3; ++i) {
        const uint8_t *plane = frame.data[i];
        int width = i == 0 ? 320 : 160, height = i == 0 ? 180 : 90;
        for (int y = 0; y < height; ++y) {
            memcpy(pixels, plane + y * frame.stride[i != 0], width);
            pixels += width;
        }
    }
    dav1d_picture_unref(&frame);
    return 0;
}
#endif
