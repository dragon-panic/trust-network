// Replay only a validated host recording. This companion has no guest channel.
#include <SDL3/SDL.h>
#include <json-c/json.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define CHECK(test) do { if (!(test)) { \
    fprintf(stderr, "%d: %s failed. %s\n", __LINE__, #test, SDL_GetError()); \
    exit(1); } } while (0)

typedef json_object Json;

static Json *field(Json *obj, const char *name) {
    Json *value = json_object_object_get(obj, name);
    CHECK(value);
    return value;
}

static Json *item(Json *list, int n) {
    Json *value = json_object_array_get_idx(list, n);
    CHECK(value);
    return value;
}

static int num(Json *list, int n) {
    return json_object_get_int(item(list, n));
}

static void color(SDL_Renderer *renderer, Json *rgba) {
    CHECK(SDL_SetRenderDrawColor(renderer, num(rgba, 0), num(rgba, 1), num(rgba, 2), num(rgba, 3)));
}

static SDL_Texture *texture(SDL_Renderer *renderer, Json *image) {
    int w = json_object_get_int(field(image, "width"));
    int h = json_object_get_int(field(image, "height"));
    Json *rgba = field(image, "rgba");
    CHECK(w > 0 && h > 0 && w <= 4096 && h <= 4096);
    CHECK(json_object_array_length(rgba) == (size_t)(4*w*h));
    SDL_Surface *surface = SDL_CreateSurface(w, h, SDL_PIXELFORMAT_RGBA32);
    CHECK(surface);
    for (int y = 0; y < h; ++y) {
        Uint8 *row = (Uint8 *)surface->pixels + y * surface->pitch;
        for (int i = 0; i < 4*w; ++i)
            row[i] = num(rgba, 4*w*y + i);
    }
    SDL_Texture *result = SDL_CreateTextureFromSurface(renderer, surface);
    CHECK(result);
    SDL_DestroySurface(surface);
    CHECK(SDL_SetTextureScaleMode(result, SDL_SCALEMODE_NEAREST));
    CHECK(SDL_SetTextureBlendMode(result, SDL_BLENDMODE_BLEND));
    return result;
}

static void draw(SDL_Renderer *renderer, Json *commands, Json *images, SDL_Texture **textures,
                 int width, int height) {
    SDL_Rect clips[65] = {{0, 0, width, height}};
    size_t depth = 0;
    CHECK(SDL_SetRenderDrawBlendMode(renderer, SDL_BLENDMODE_BLEND));
    for (size_t i = 0; i < json_object_array_length(commands); ++i) {
        Json *cmd = item(commands, i);
        const char *op = json_object_get_string(item(cmd, 0));
        if (!strcmp(op, "clip")) {
            SDL_Rect box = {num(cmd, 1), num(cmd, 2), num(cmd, 3), num(cmd, 4)};
            CHECK(depth + 1 < SDL_arraysize(clips));
            if (!SDL_GetRectIntersection(&box, &clips[depth], &clips[depth+1]))
                clips[depth+1] = (SDL_Rect){0};
            depth++;
            CHECK(SDL_SetRenderClipRect(renderer, &clips[depth]));
        } else if (!strcmp(op, "pop")) {
            CHECK(depth);
            CHECK(SDL_SetRenderClipRect(renderer, &clips[--depth]));
        } else if (SDL_RectEmpty(&clips[depth])) {
            continue;
        } else if (!strcmp(op, "clear")) {
            color(renderer, item(cmd, 1));
            CHECK(SDL_RenderClear(renderer));
        } else if (!strcmp(op, "rect")) {
            SDL_FRect box = {num(cmd, 1), num(cmd, 2), num(cmd, 3), num(cmd, 4)};
            color(renderer, item(cmd, 5));
            CHECK(SDL_RenderFillRect(renderer, &box));
        } else if (!strcmp(op, "line")) {
            color(renderer, item(cmd, 5));
            CHECK(SDL_RenderLine(renderer, num(cmd, 1), num(cmd, 2), num(cmd, 3), num(cmd, 4)));
        } else if (!strcmp(op, "sprite")) {
            SDL_FRect box = {num(cmd, 2), num(cmd, 3), num(cmd, 4), num(cmd, 5)};
            SDL_FlipMode flip = json_object_get_boolean(item(cmd, 6)) ?
                                SDL_FLIP_HORIZONTAL : SDL_FLIP_NONE;
            size_t j = 0;
            while (j < json_object_array_length(images)
                   && !json_object_equal(field(item(images, j), "id"), item(cmd, 1)))
                j++;
            CHECK(j < json_object_array_length(images));
            CHECK(SDL_RenderTextureRotated(renderer, textures[j], NULL, &box, 0, NULL, flip));
        } else {
            CHECK(false);
        }
    }
    CHECK(depth == 0);
}

static void capture(SDL_Renderer *renderer, int w, int h) {
    SDL_Surface *frame = SDL_RenderReadPixels(renderer, NULL);
    CHECK(frame && frame->w == w && frame->h == h);
    SDL_Surface *rgba = SDL_ConvertSurface(frame, SDL_PIXELFORMAT_RGBA32);
    CHECK(rgba);
    for (int y = 0; y < h; ++y)
        CHECK(fwrite((Uint8 *)rgba->pixels + y * rgba->pitch, 4, w, stdout) == (size_t)w);
    SDL_DestroySurface(frame);
    SDL_DestroySurface(rgba);
}

int main(int argc, char **argv) {
    CHECK(argc == 2);
    Json *frame = json_object_from_file(argv[1]);
    CHECK(frame);
    int w = json_object_get_int(field(frame, "width"));
    int h = json_object_get_int(field(frame, "height"));
    CHECK(w > 0 && h > 0 && w <= 4096 && h <= 4096);
    CHECK(SDL_Init(SDL_INIT_VIDEO));
    SDL_Window *window = SDL_CreateWindow("Offline host preview", w, h, SDL_WINDOW_RESIZABLE);
    CHECK(window);
    SDL_Renderer *renderer = SDL_CreateRenderer(window, "software");
    CHECK(renderer);
    Json *images = field(frame, "images");
    SDL_Texture *textures[256];
    CHECK(json_object_array_length(images) <= SDL_arraysize(textures));
    for (size_t i = 0; i < json_object_array_length(images); ++i)
        textures[i] = texture(renderer, item(images, i));
    draw(renderer, field(frame, "commands"), images, textures, w, h);
    capture(renderer, w, h);
    CHECK(SDL_RenderPresent(renderer));

    // The dummy driver has a real window and resize events, no physical keyboard.
    CHECK(SDL_SetRenderLogicalPresentation(renderer, w, h, SDL_LOGICAL_PRESENTATION_LETTERBOX));
    CHECK(SDL_SetWindowSize(window, h, w));
    CHECK(SDL_SyncWindow(window));
    SDL_PumpEvents();
    SDL_FRect display;
    CHECK(SDL_GetRenderLogicalPresentationRect(renderer, &display));
    float x, y;
    CHECK(SDL_RenderCoordinatesFromWindow(renderer, h/2.f, w/2.f, &x, &y));
    fprintf(stderr, "SDL %s, keyboard focus %s, %d x %d contains %.0f x %.0f, center %.2f %.2f\n",
            SDL_GetCurrentVideoDriver(), SDL_GetKeyboardFocus() == window ? "yes" : "no",
            h, w, display.w, display.h, x, y);
    CHECK(fabsf(x - w/2.f) <= 2 && fabsf(y - h/2.f) <= 2);
    SDL_Window *review = SDL_CreateWindow("Host", 160, 120, 0);
    CHECK(review);
    SDL_PumpEvents();
    CHECK(SDL_GetKeyboardFocus() == review);
    SDL_DestroyWindow(review);
    CHECK(SDL_RaiseWindow(window));
    SDL_PumpEvents();
    fprintf(stderr, "SDL focus after review closes and raises companion: %s\n",
            SDL_GetKeyboardFocus() == window ? "restored" : "absent");
    for (size_t i = 0; i < json_object_array_length(images); ++i)
        SDL_DestroyTexture(textures[i]);
    SDL_DestroyRenderer(renderer);
    SDL_DestroyWindow(window);
    SDL_Quit();
    json_object_put(frame);
}
