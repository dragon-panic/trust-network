// One reviewed Ogg Opus stream, mono, 48 kHz, 20 ms packets. Same pipe-only
// process policy as the WebM decoder. Return at most eight seconds of PCM.
#include <ogg/ogg.h>
#include <opus/opus.h>
#include <string.h>
#include <unistd.h>

int tn_restrict_worker(void);

enum { CAPACITY = 128 * 1024, SKIP = 312, LIMIT = 8 * 48000 };
static opus_int16 samples[LIMIT + SKIP + 960];

static int send_bytes(const void *data, size_t size) {
    const char *p = data;
    while (size) {
        ssize_t out = write(1, p, size);
        if (out <= 0) return 1;
        p += out;
        size -= out;
    }
    return 0;
}

int main(void) {
    if (tn_restrict_worker() || send_bytes("TNA1", 4)) return 1;
    ogg_sync_state sync;
    ogg_stream_state stream;
    if (ogg_sync_init(&sync) || ogg_stream_init(&stream, 0)) return 1;
    char *data = ogg_sync_buffer(&sync, CAPACITY + 1);
    if (!data) return 1;
    int size = 0;
    for (;;) {
        ssize_t n = read(0, data + size, CAPACITY + 1 - size);
        if (n < 0 || size + n > CAPACITY) return 1;
        if (!n) break;
        size += n;
    }
    if (ogg_sync_wrote(&sync, size)) return 1;
    int error;
    OpusDecoder *decoder = opus_decoder_create(48000, 1, &error);
    if (!decoder || error) return 1;
    int used = 0, end = 0, page_no = 0;
    while (size) {
        ogg_page page;
        long n = ogg_sync_pageseek(&sync, &page);
        if (n <= 0 || n > size || end || ogg_page_pageno(&page) != page_no++ ||
            ogg_stream_pagein(&stream, &page)) return 1;
        size -= n;
        ogg_packet p;
        int result;
        while ((result = ogg_stream_packetout(&stream, &p))) {
            if (result < 0 || end) return 1;
            if (p.packetno == 0) {
                static const unsigned char head[] = "OpusHead\1\1\x38\1\x80\xbb\0\0\0\0\0";
                if (p.bytes != 19 || memcmp(p.packet, head, 19)) return 1;
            } else if (p.packetno == 1) {
                if (p.bytes < 8 || p.bytes > 1024 || memcmp(p.packet, "OpusTags", 8)) return 1;
            } else {
                if (p.bytes < 1 || p.bytes > 1275 || used >= LIMIT + SKIP ||
                    opus_decode(decoder, p.packet, p.bytes, samples + used, 960, 0) != 960) return 1;
                used += 960;
                if (p.e_o_s) {
                    if (p.granulepos <= used - 960 || p.granulepos > used ||
                        p.granulepos > LIMIT + SKIP) return 1;
                    end = p.granulepos;
                } else if (p.granulepos != -1 && p.granulepos != used) return 1;
            }
        }
    }
    if (end <= SKIP) return 1;
    return send_bytes(samples + SKIP, (end - SKIP) * sizeof(*samples));
}
