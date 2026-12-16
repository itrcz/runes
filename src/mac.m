#import <AppKit/AppKit.h>
#include <stdatomic.h>
#import <AudioToolbox/AudioToolbox.h>

extern void *load_rom(const uint8_t *, size_t);
extern void run_frame(void *, uint8_t, uint32_t *, float *);
static void *nes;
static _Atomic uint8_t keys, pressed;
static uint32_t pixels[240 * 256];

// Порядок битов контроллера: A, B, Select, Start, вверх, вниз, влево, вправо.
static uint8_t codes[8] = {7, 6, 49, 36, 126, 125, 123, 124};
static const uint8_t available[] = {
    36,49,126,125,123,124,48,51,76,
    0,11,8,2,14,3,5,4,34,38,40,37,46,45,31,35,12,15,1,17,32,9,13,7,16,6,
    29,18,19,20,21,23,22,26,28,25
};
static NSInteger keyIndex(uint8_t code) {
    return (const uint8_t *)memchr(available, code, sizeof available) - available;
}
static NSUserDefaults *prefs;
static NSPopUpButton *bindings[8];

@interface Controls : NSObject
@end
@implementation Controls
+ (void)change:(NSPopUpButton *)sender {
    NSInteger i = sender.tag;
    uint8_t code = available[sender.indexOfSelectedItem];
    // При конфликте меняем назначения местами, чтобы не потерять кнопку.
    for (int j = 0; j < 8; j++) {
        if (j != i && codes[j] == code) {
            codes[j] = codes[i];
            [bindings[j] selectItemAtIndex:keyIndex(codes[j])];
        }
    }
    codes[i] = code;
}
@end

static NSArray *keyNames(void) {
    return [@"Enter Пробел ↑ ↓ ← → Tab Delete NumEnter A B C D E F G H I J K L M N O P Q R S T U V W X Y Z 0 1 2 3 4 5 6 7 8 9"
        componentsSeparatedByString:@" "];
}

static NSView *gamePanel(NSPopUpButton *list) {
    NSArray *labels = @[@"A", @"B", @"Select", @"Start", @"Вверх", @"Вниз", @"Влево", @"Вправо"];
    NSArray *options = keyNames();
    NSView *panel = [[NSView alloc] initWithFrame:NSMakeRect(0, 0, 380, 178)];
    list.frame = NSMakeRect(0, 151, 380, 26);
    [panel addSubview:list];
    for (int i = 0; i < 8; i++) {
        int x = i / 4 * 198, y = 108 - i % 4 * 34;
        NSTextField *label = [NSTextField labelWithString:labels[i]];
        label.frame = NSMakeRect(x, y + 3, 66, 20);
        [panel addSubview:label];
        NSPopUpButton *b = [[NSPopUpButton alloc] initWithFrame:NSMakeRect(x + 66, y, 116, 26) pullsDown:NO];
        [b addItemsWithTitles:options];
        [b selectItemAtIndex:keyIndex(codes[i])];
        b.tag = i;
        b.target = Controls.class;
        b.action = @selector(change:);
        bindings[i] = b;
        [panel addSubview:b];
    }
    return panel;
}

@interface Screen : NSView
@end

@implementation Screen
- (BOOL)acceptsFirstResponder { return YES; }
- (void)windowWillClose:(NSNotification *)note { [NSApp terminate:nil]; }
- (void)windowDidResignKey:(NSNotification *)note { keys = pressed = 0; }

static uint8_t button(NSEvent *event) {
    // Используем физические клавиши независимо от раскладки.
    for (int i = 0; i < 8; i++)
        if (event.keyCode == codes[i]) return 1 << i;
    return 0;
}
- (void)keyDown:(NSEvent *)event {
    if (event.keyCode == 53) [NSApp terminate:nil];
    if (!event.isARepeat) pressed |= button(event);
    keys |= button(event);
}
- (void)keyUp:(NSEvent *)event { keys &= ~button(event); }

- (void)drawRect:(NSRect)rect {
    CGColorSpaceRef space = CGColorSpaceCreateDeviceRGB();
    CGDataProviderRef data = CGDataProviderCreateWithData(NULL, pixels, sizeof pixels, NULL);
    CGImageRef frame = CGImageCreate(256, 240, 8, 32, 1024, space,
        kCGBitmapByteOrder32Little | kCGImageAlphaNoneSkipFirst,
        data, NULL, false, kCGRenderingIntentDefault);
    CGContextRef ctx = NSGraphicsContext.currentContext.CGContext;
    CGContextSetInterpolationQuality(ctx, kCGInterpolationNone);
    CGContextDrawImage(ctx, self.bounds, frame);
    CGImageRelease(frame);
    CGDataProviderRelease(data);
    CGColorSpaceRelease(space);
}
@end

static void check(OSStatus result) {
    if (result) { fprintf(stderr, "AudioQueue error %d\n", (int)result); exit(1); }
}

static NSArray *gamesIn(NSString *dir) {
    NSFileManager *fm = NSFileManager.defaultManager;
    NSMutableArray *names = [NSMutableArray array];
    for (NSString *name in [fm contentsOfDirectoryAtPath:dir error:NULL]) {
        if (![name.pathExtension.lowercaseString isEqualToString:@"nes"]) continue;
        NSString *path = [[dir stringByAppendingPathComponent:name] stringByResolvingSymlinksInPath];
        if ([[fm attributesOfItemAtPath:path error:NULL].fileType isEqual:NSFileTypeRegular])
            [names addObject:name];
    }
    return [names sortedArrayUsingSelector:@selector(localizedStandardCompare:)];
}

static NSString *chooseGame(void) {
    NSString *dir = NSBundle.mainBundle.executablePath.stringByResolvingSymlinksInPath.stringByDeletingLastPathComponent;
    NSArray *names = gamesIn(dir);
    NSAlert *alert = [NSAlert new];
    if (!names.count) {
        alert.messageText = @"Нет игр рядом с TinyNES";
        alert.informativeText = [@"Добавьте файлы .nes в папку " stringByAppendingString:dir];
        [alert runModal];
        return nil;
    }
    alert.messageText = @"Выберите игру";
    NSPopUpButton *list = [[NSPopUpButton alloc] initWithFrame:NSMakeRect(0, 0, 350, 26) pullsDown:NO];
    [list addItemsWithTitles:names];
    alert.informativeText = @"На заставке нажмите клавишу Start. Если выбрать занятую клавишу, назначения поменяются местами.";
    alert.accessoryView = gamePanel(list);
    [alert addButtonWithTitle:@"Играть"];
    [alert addButtonWithTitle:@"Отмена"];
    if ([alert runModal] != NSAlertFirstButtonReturn) return nil;
    [prefs setObject:[NSData dataWithBytes:codes length:8] forKey:@"keys"];
    for (int i = 0; i < 8; i++) bindings[i] = nil;
    return [dir stringByAppendingPathComponent:list.titleOfSelectedItem];
}

int main(int argc, char **argv) {
    @autoreleasepool {
        if (argc > 2) { fprintf(stderr, "Usage: ./nes [file.nes]\n"); return 1; }
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];
        [NSApp activateIgnoringOtherApps:YES];
        prefs = [[NSUserDefaults alloc] initWithSuiteName:@"local.tinynes.controls"];
        NSData *saved = [prefs dataForKey:@"keys"];
        const uint8_t *map = saved.bytes;
        BOOL valid = saved.length == 8;
        for (int i = 0; valid && i < 8; i++)
            valid = memchr(available, map[i], sizeof available) && !memchr(map, map[i], i);
        if (valid) memcpy(codes, map, 8);
        NSString *choice = argc == 1 ? chooseGame() : nil;
        const char *path = argc == 2 ? argv[1] : choice.fileSystemRepresentation;
        if (!path) return 0;
        FILE *file = fopen(path, "rb");
        if (!file) { perror(path); return 1; }
        uint8_t rom[16 + 32768 + 8192];
        size_t len = fread(rom, 1, sizeof rom, file);
        fclose(file);
        if (!(nes = load_rom(rom, len))) return 1;
        NSRect size = NSMakeRect(0, 0, 768, 720);
        NSWindow *window = [[NSWindow alloc] initWithContentRect:size
            styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable
            backing:NSBackingStoreBuffered defer:NO];
        window.releasedWhenClosed = NO;
        window.title = [NSString stringWithFormat:@"TinyNES  ·  %@     |     Start: %@    A: %@    B: %@",
            [NSString stringWithUTF8String:path].lastPathComponent, keyNames()[keyIndex(codes[3])],
            keyNames()[keyIndex(codes[0])], keyNames()[keyIndex(codes[1])]];
        Screen *screen = [[Screen alloc] initWithFrame:size];
        window.delegate = (id<NSWindowDelegate>)screen;
        window.contentView = screen;
        [window makeFirstResponder:screen];
        [window center];
        [window makeKeyAndOrderFront:nil];
        [NSApp activateIgnoringOtherApps:YES];

        // Темп задаёт звуковое устройство: 48 000 отсчётов / 60 кадров = 800.
        AudioStreamBasicDescription format = {48000, kAudioFormatLinearPCM,
            kAudioFormatFlagsNativeFloatPacked, 4, 1, 4, 1, 32, 0};
        // Звук не ждёт AppKit. В очереди держим максимум один кадр для показа.
        dispatch_queue_t worker = dispatch_queue_create("nes.audio", DISPATCH_QUEUE_SERIAL);
        dispatch_set_target_queue(worker, dispatch_get_global_queue(QOS_CLASS_USER_INTERACTIVE, 0));
        dispatch_semaphore_t ready = dispatch_semaphore_create(1);
        static uint32_t frame[240 * 256], pending[240 * 256];
        AudioQueueRef queue;
        AudioQueueOutputCallbackBlock fill = ^(AudioQueueRef q, AudioQueueBufferRef b) {
            uint8_t input = atomic_exchange(&pressed, 0) | atomic_load(&keys);
            run_frame(nes, input, frame, b->mAudioData);
            b->mAudioDataByteSize = 800 * sizeof(float);
            check(AudioQueueEnqueueBuffer(q, b, 0, NULL));
            if (dispatch_semaphore_wait(ready, DISPATCH_TIME_NOW) == 0) {
                memcpy(pending, frame, sizeof frame);
                dispatch_async(dispatch_get_main_queue(), ^{
                    memcpy(pixels, pending, sizeof pixels);
                    dispatch_semaphore_signal(ready);
                    screen.needsDisplay = YES;
                });
            }
        };
        check(AudioQueueNewOutputWithDispatchQueue(&queue, &format, 0,
            worker, fill));
        for (int i = 0; i < 3; i++) {
            AudioQueueBufferRef buffer;
            check(AudioQueueAllocateBuffer(queue, 800 * sizeof(float), &buffer));
            fill(queue, buffer);
        }
        check(AudioQueueStart(queue, NULL));
        [NSApp run];
        return 0;
    }
}
