// Only called after the decoder has closed unrelated descriptors and
// restricted itself to anonymous memory, fixed pipes and bounded CPU.
#include <png.h>
#include <turbojpeg.h>
#include <stdint.h>
#include <stdlib.h>

#define MAX_PIXELS (16u * 1024 * 1024)

static int fits(unsigned w, unsigned h) {
    return w && h && w <= 16384 && h <= 16384 && w * h <= MAX_PIXELS;
}

static unsigned char *read_png(const unsigned char *data, size_t size, unsigned *w, unsigned *h) {
    png_image image = { .version = PNG_IMAGE_VERSION };
    unsigned char *rgb = NULL;
    png_color background = { .red = 255, .green = 255, .blue = 255 };
    if (png_image_begin_read_from_memory(&image, data, size) && fits(image.width, image.height)) {
        *w = image.width;
        *h = image.height;
        image.format = PNG_FORMAT_RGB;
        rgb = malloc(PNG_IMAGE_SIZE(image));
        if (rgb && !png_image_finish_read(&image, &background, rgb, 0, NULL)) {
            free(rgb);
            rgb = NULL;
        }
    }
    png_image_free(&image);
    return rgb;
}

static unsigned char *read_jpeg(const unsigned char *data, size_t size, unsigned *w, unsigned *h) {
    tjhandle decoder = tj3Init(TJINIT_DECOMPRESS);
    if (!decoder)
        return NULL;
    unsigned char *rgb = NULL;
    if (tj3Set(decoder, TJPARAM_STOPONWARNING, 1) == 0 &&
        tj3Set(decoder, TJPARAM_MAXMEMORY, 96) == 0 &&
        tj3DecompressHeader(decoder, data, size) == 0) {
        *w = tj3Get(decoder, TJPARAM_JPEGWIDTH);
        *h = tj3Get(decoder, TJPARAM_JPEGHEIGHT);
        if (fits(*w, *h)) {
            rgb = malloc(3u * *w * *h);
            if (rgb && tj3Decompress8(decoder, data, size, rgb, 0, TJPF_RGB) != 0) {
                free(rgb);
                rgb = NULL;
            }
        }
    }
    tj3Destroy(decoder);
    return rgb;
}

// Return a bounded RGB plane without metadata. Preserve the aspect ratio.
int tn_photo(int png, const unsigned char *data, size_t size, unsigned char *plane,
             unsigned max_w, unsigned max_h, unsigned *width, unsigned *height) {
    unsigned w, h;
    unsigned char *rgb = (png ? read_png : read_jpeg)(data, size, &w, &h);
    if (!rgb)
        return -1;
    unsigned dx = w, dy = h;
    if (dx > max_w || dy > max_h) {
        if (dx * max_h >= dy * max_w) {
            dy = (h * max_w + w / 2) / w;
            dx = max_w;
        } else {
            dx = (w * max_h + h / 2) / h;
            dy = max_h;
        }
    }
    if (!dx) dx = 1;
    if (!dy) dy = 1;
    for (unsigned y = 0; y < dy; ++y) {
        unsigned sy = ((2*y + 1) * h) / (2*dy);
        for (unsigned x = 0; x < dx; ++x) {
            unsigned sx = ((2*x + 1) * w) / (2*dx);
            for (unsigned k = 0; k < 3; ++k)
                plane[3*(y*dx + x) + k] = rgb[3*(sy*w + sx) + k];
        }
    }
    free(rgb);
    *width = dx;
    *height = dy;
    return 0;
}

// This second process receives only the reviewed pixel plane. No original
// chunks, EXIF or other metadata can pass through the encoder interface.
size_t tn_png(const unsigned char *rgb, unsigned w, unsigned h,
              unsigned char *result, size_t capacity) {
    png_image image = { .version = PNG_IMAGE_VERSION, .width = w, .height = h,
                        .format = PNG_FORMAT_RGB };
    png_alloc_size_t size = capacity;
    int ok = png_image_write_to_memory(&image, result, &size, 0, rgb, 0, NULL);
    png_image_free(&image);
    return ok && size <= capacity ? size : 0;
}
