#import <AppKit/AppKit.h>
#import <IOKit/IOKitLib.h>
#include <sys/sysctl.h>
#include <net/if.h>
#include <net/if_mib.h>
#include <libproc.h>

static NSString *const reopenNotification = @"app.tidy.cleaner.reopen";

char *tidy_app_icon(const char *path) {
    @autoreleasepool {
        NSImage *image = [NSWorkspace.sharedWorkspace iconForFile:[NSString stringWithUTF8String:path]];
        NSRect rect = NSMakeRect(0, 0, 64, 64);
        CGImageRef cg = [image CGImageForProposedRect:&rect context:nil hints:nil];
        if (!cg) return NULL;
        NSBitmapImageRep *rep = [[NSBitmapImageRep alloc] initWithCGImage:cg];
        NSData *png = [rep representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
        return png ? strdup([png base64EncodedStringWithOptions:0].UTF8String) : NULL;
    }
}

void tidy_request_reopen(void) {
    @autoreleasepool {
        [NSDistributedNotificationCenter.defaultCenter postNotificationName:reopenNotification
            object:nil userInfo:nil deliverImmediately:YES];
    }
}

static void showWindow(NSWindow *window) {
    if (!window) return;
    [NSApp activateIgnoringOtherApps:YES];
    if (window.miniaturized) [window deminiaturize:nil];
    [window makeKeyAndOrderFront:nil];
}

void tidy_show_window(void *ptr) { showWindow((__bridge NSWindow *)ptr); }

void tidy_listen_reopen(void *ptr) {
    __weak NSWindow *window = (__bridge NSWindow *)ptr;
    [NSDistributedNotificationCenter.defaultCenter addObserverForName:reopenNotification object:nil
        queue:NSOperationQueue.mainQueue usingBlock:^(__unused NSNotification *note) { showWindow(window); }];
}

static NSString *uptime(void) {
    struct timeval boot;
    size_t len = sizeof(boot);
    if (sysctlbyname("kern.boottime", &boot, &len, NULL, 0) || len != sizeof(boot)) return @"Unavailable";
    // Match /usr/bin/uptime, which rounds to the nearest minute.
    long mins = (MAX(0, time(NULL) - boot.tv_sec) + 30) / 60;
    return [NSString stringWithFormat:@"%ldd %ldh %ldm", mins / 1440, mins / 60 % 24, mins % 60];
}

bool tidy_link_bytes(unsigned index, uint64_t *rx, uint64_t *tx, bool *active) {
    int mib[] = {CTL_NET, PF_LINK, NETLINK_GENERIC, IFMIB_IFDATA, (int)index, IFDATA_GENERAL};
    struct ifmibdata link;
    size_t len = sizeof(link);
    if (sysctl(mib, 6, &link, &len, NULL, 0) || len < sizeof(link)) return false;
    *rx = link.ifmd_data.ifi_ibytes;
    *tx = link.ifmd_data.ifi_obytes;
    *active = (link.ifmd_flags & (IFF_UP | IFF_RUNNING)) == (IFF_UP | IFF_RUNNING);
    return true;
}

bool tidy_disk_bytes(uint64_t *read, uint64_t *written) {
    io_iterator_t devices;
    if (IOServiceGetMatchingServices(0, IOServiceMatching("IOBlockStorageDriver"), &devices)) return false;
    bool found = false;
    io_service_t device;
    while ((device = IOIteratorNext(devices))) {
        NSDictionary *stats = CFBridgingRelease(IORegistryEntryCreateCFProperty(device, CFSTR("Statistics"), NULL, 0));
        IOObjectRelease(device);
        if (!stats[@"Bytes (Read)"] || !stats[@"Bytes (Write)"]) continue;
        *read += [stats[@"Bytes (Read)"] unsignedLongLongValue];
        *written += [stats[@"Bytes (Write)"] unsignedLongLongValue];
        found = true;
    }
    IOObjectRelease(devices);
    return found;
}

typedef NS_ENUM(NSInteger, Metric) { CPU = 1, RAM, Disk, Network };

// Do not infer the cluster type from core order. It differs across chips.
static NSDictionary *coreTypes(void) {
    NSMutableDictionary *types = [NSMutableDictionary dictionary];
    io_registry_entry_t cpus = IORegistryEntryFromPath(0, "IODeviceTree:/cpus");
    if (!cpus) return types;
    io_iterator_t children;
    if (!IORegistryEntryGetChildIterator(cpus, kIODeviceTreePlane, &children)) {
        io_registry_entry_t cpu;
        while ((cpu = IOIteratorNext(children))) {
            NSNumber *index = CFBridgingRelease(IORegistryEntryCreateCFProperty(cpu, CFSTR("logical-cpu-id"), NULL, 0));
            NSData *type = CFBridgingRelease(IORegistryEntryCreateCFProperty(cpu, CFSTR("cluster-type"), NULL, 0));
            if ([index isKindOfClass:NSNumber.class] && [type isKindOfClass:NSData.class] && type.length) {
                types[index] = @(*(const char *)type.bytes);
            }
            IOObjectRelease(cpu);
        }
        IOObjectRelease(children);
    }
    IOObjectRelease(cpus);
    return types;
}

static NSString *title(Metric m) { return @[@"", @"CPU", @"RAM", @"Disk", @"Network"][m]; }
static NSString *pct(double v) { return [NSString stringWithFormat:@"%.0f%%", v]; }
static NSString *bytes(double n, BOOL memory) {
    double base = memory ? 1024 : 1000;
    int i = 0;
    while (n >= base && i < 4) { n /= base; i++; }
    return [NSString stringWithFormat:@"%.*f %@", i && n < 10 ? 2 : i && n < 100 ? 1 : 0,
            n, @[@"B", @"KB", @"MB", @"GB", @"TB"][i]];
}
static NSString *speed(double n) { return [bytes(n, NO) stringByAppendingString:@"/s"]; }

// Draw by cap height rather than by line spacing. The status item and popover are flipped.
static void text(NSString *str, CGFloat x, CGFloat y, CGFloat width, CGFloat size,
                 CGFloat weight, NSColor *color, NSTextAlignment align) {
    NSFont *font = [NSFont monospacedDigitSystemFontOfSize:size weight:weight];
    NSMutableParagraphStyle *style = [NSMutableParagraphStyle new];
    style.alignment = align;
    style.lineBreakMode = NSLineBreakByTruncatingTail;
    CGFloat top = round((y + font.capHeight / 2 - font.ascender) * 2) / 2;
    [str drawInRect:NSMakeRect(x, top, width, ceil(font.ascender - font.descender) + 3)
     withAttributes:@{NSFontAttributeName:font, NSForegroundColorAttributeName:color,
                      NSParagraphStyleAttributeName:style}];
}

static NSImage *badge(Metric m, NSString *top, NSString *bottom) {
    CGFloat w = m == Network ? 39 : 31;
    NSImage *image = [NSImage imageWithSize:NSMakeSize(w, 22) flipped:YES drawingHandler:^BOOL(__unused NSRect rect) {
        if (m == Network) {
            for (int i = 0; i < 2; i++) {
                CGFloat y = 5.5 + i * 10;
                text(i ? @"↓" : @"↑", 0, y, 10, 10, NSFontWeightSemibold, NSColor.blackColor, NSTextAlignmentLeft);
                text(i ? bottom : top, 10, y, w - 10, 10, NSFontWeightMedium, NSColor.blackColor, NSTextAlignmentRight);
            }
        } else {
            text(top, 0, 4.5, w, 8, NSFontWeightMedium, NSColor.blackColor, NSTextAlignmentCenter);
            text(bottom, 0, 15, w, 11.5, NSFontWeightMedium, NSColor.blackColor, NSTextAlignmentCenter);
        }
        return YES;
    }];
    image.template = YES;
    return image;
}

#define ink NSColor.labelColor
#define muted NSColor.secondaryLabelColor
#define blue NSColor.systemBlueColor
#define red NSColor.systemRedColor
#define orange NSColor.systemOrangeColor
#define teal NSColor.systemTealColor
#define reg NSFontWeightRegular
#define bold NSFontWeightSemibold
#define left NSTextAlignmentLeft
#define right NSTextAlignmentRight
#define center NSTextAlignmentCenter

static void box(NSRect rect, CGFloat radius, NSColor *color) {
    [color setFill];
    [[NSBezierPath bezierPathWithRoundedRect:rect xRadius:radius yRadius:radius] fill];
}
static void heading(NSString *label, CGFloat y) {
    text(label, 16, y, 288, 13, bold, ink, left);
}
static void row(NSString *label, NSString *value, CGFloat y, NSColor *color) {
    if (color) box(NSMakeRect(16, y - 3, 7, 7), 3.5, color);
    text(label, color ? 31 : 16, y, 148, 13, reg, ink, left);
    text(value, 166, y, 138, 13, bold, ink, right);
}
static void summary(NSString *label, NSString *value, CGFloat y) {
    text(label, 149, y, 158, 11, reg, muted, left);
    text(value, 149, y + 16, 158, 15, bold, ink, left);
}
static void ring(NSString *label, double total, NSArray<NSNumber *> *parts, NSArray<NSColor *> *colors) {
    CGFloat angle = -90;
    for (NSInteger i = -1; i < (NSInteger)parts.count; i++) {
        CGFloat end = i < 0 ? 270 : MIN(270, angle + parts[i].doubleValue * 3.6);
        if (end <= angle) continue;
        NSBezierPath *arc = [NSBezierPath bezierPath];
        [arc appendBezierPathWithArcWithCenter:NSMakePoint(75, 109) radius:46 startAngle:angle endAngle:end];
        arc.lineWidth = 9;
        if (i >= 0 && parts.count == 1) arc.lineCapStyle = NSLineCapStyleRound;
        [(i < 0 ? [muted colorWithAlphaComponent:0.2] : colors[i]) setStroke];
        [arc stroke];
        if (i >= 0) angle = end;
    }
    text(pct(total), 29, 101, 92, 23, bold, ink, center);
    text(label, 36, 123, 78, 11, NSFontWeightMedium, muted, center);
}

static const NSRect graph = {{16, 202}, {288, 76}};
static const int historyLimit = 120;

@interface TidyDetails : NSView <NSViewToolTipOwner>
@property (nonatomic) Metric metric;
@property (nonatomic, strong) NSMutableArray<NSDictionary *> *history;
@property (nonatomic, strong) NSView *selection;
@property (nonatomic, strong) NSArray<NSButton *> *tabs;
@property (nonatomic, strong) NSDictionary *inspected;
@property (nonatomic, strong) NSDictionary *clusters;
@property (nonatomic, strong) NSCache *icons;
@property (nonatomic, strong) NSMutableArray<NSString *> *processTips;
@end

@interface TidyMonitor : NSObject
@property (strong) NSMutableArray<NSStatusItem *> *items;
@property (strong) TidyDetails *details;
@property (strong) NSPopover *popover;
@property (strong) NSMenu *menu;
@property (strong) id keys;
@property (strong) NSPanel *hint;
@property int pending;
@property double quitUntil;
@end

@implementation TidyMonitor
- (instancetype)init {
    if (!(self = [super init])) return nil;
    _items = [NSMutableArray array];
    _menu = [NSMenu new];
    for (NSString *label in @[@"Open Tidy", @"Scan junk", @"Check for updates", @"Quit Tidy"]) {
        NSMenuItem *item = [_menu addItemWithTitle:label action:@selector(choose:) keyEquivalent:@""];
        item.target = self;
        item.tag = _menu.numberOfItems;
    }
    // AppKit inserts new items on the left. Keep their widths constant as values change.
    for (Metric m = Network; m >= CPU; m--) {
        NSStatusItem *item = [NSStatusBar.systemStatusBar statusItemWithLength:m == Network ? 44 : 33];
        if (!item.button) return nil;
        item.button.tag = m;
        item.button.target = self;
        item.button.action = @selector(toggle:);
        [item.button sendActionOn:NSEventMaskLeftMouseDown | NSEventMaskRightMouseDown];
        [item.button setAccessibilityLabel:[@"Tidy " stringByAppendingString:title(m)]];
        [_items addObject:item];
    }
    __weak TidyMonitor *weakSelf = self;
    _keys = [NSEvent addLocalMonitorForEventsMatchingMask:NSEventMaskKeyDown handler:^NSEvent *(NSEvent *e) {
        TidyMonitor *monitor = weakSelf;
        NSEventModifierFlags modifiers = e.modifierFlags & (NSEventModifierFlagCommand | NSEventModifierFlagShift | NSEventModifierFlagOption | NSEventModifierFlagControl);
        if (monitor && modifiers == NSEventModifierFlagCommand && [e.charactersIgnoringModifiers.lowercaseString isEqualToString:@"q"]) {
            if (!e.isARepeat) [monitor confirmQuit:e.timestamp];
            return nil;
        }
        [monitor resetQuit];
        return e;
    }];
    return self;
}
- (void)resetQuit {
    self.quitUntil = 0;
    [self.hint orderOut:nil];
    [NSObject cancelPreviousPerformRequestsWithTarget:self selector:@selector(resetQuit) object:nil];
}
- (void)confirmQuit:(double)now {
    if (now < self.quitUntil) {
        [self resetQuit];
        self.pending = 4;
        return;
    }
    [self resetQuit];
    self.quitUntil = now + 2;
    if (!self.hint) {
        self.hint = [[NSPanel alloc] initWithContentRect:NSMakeRect(0, 0, 244, 46)
            styleMask:NSWindowStyleMaskBorderless | NSWindowStyleMaskNonactivatingPanel backing:NSBackingStoreBuffered defer:NO];
        self.hint.backgroundColor = NSColor.clearColor;
        self.hint.opaque = NO;
        self.hint.ignoresMouseEvents = YES;
        self.hint.level = NSStatusWindowLevel;
        NSVisualEffectView *bg = [[NSVisualEffectView alloc] initWithFrame:self.hint.contentView.bounds];
        bg.material = NSVisualEffectMaterialHUDWindow;
        bg.state = NSVisualEffectStateActive;
        bg.wantsLayer = YES;
        bg.layer.cornerRadius = 13;
        bg.layer.masksToBounds = YES;
        NSTextField *notice = [NSTextField labelWithString:@"Press ⌘Q again to quit Tidy"];
        notice.font = [NSFont systemFontOfSize:14 weight:bold];
        notice.alignment = center;
        notice.frame = NSMakeRect(0, 13, 244, 20);
        [bg addSubview:notice];
        self.hint.contentView = bg;
    }
    NSRect screen = NSScreen.mainScreen.visibleFrame;
    [self.hint setFrameOrigin:NSMakePoint(round(NSMidX(screen) - 122), NSMaxY(screen) - 64)];
    [self.hint orderFrontRegardless];
    [self performSelector:@selector(resetQuit) withObject:nil afterDelay:2];
}
- (void)choose:(NSMenuItem *)sender {
    self.pending = (int)sender.tag;
    [self.popover close];
}
- (void)openMenu:(NSButton *)sender {
    CGFloat bottom = sender.isFlipped ? NSMaxY(sender.bounds) : NSMinY(sender.bounds);
    [self.menu popUpMenuPositioningItem:nil atLocation:NSMakePoint(0, bottom) inView:sender];
}
- (void)toggle:(NSStatusBarButton *)sender {
    BOOL same = self.popover.shown && self.details.metric == sender.tag;
    self.popover.animates = NO;
    [self.popover close];
    if (NSApp.currentEvent.type == NSEventTypeRightMouseDown || (NSApp.currentEvent.modifierFlags & NSEventModifierFlagControl)) {
        [self openMenu:sender];
        return;
    }
    if (same) return;
    if (!self.popover) {
        self.popover = [NSPopover new];
        self.popover.behavior = NSPopoverBehaviorTransient;
        NSViewController *vc = [NSViewController new];
        vc.view = self.details;
        self.popover.contentViewController = vc;
    }
    self.details.metric = sender.tag;
    self.popover.animates = !NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion;
    [NSApp activateIgnoringOtherApps:YES];
    [self.popover showRelativeToRect:sender.bounds ofView:sender preferredEdge:NSRectEdgeMinY];
    // Keep the popover attached to the full-screen space under the menu bar.
    NSWindow *window = self.popover.contentViewController.view.window;
    window.collectionBehavior |= NSWindowCollectionBehaviorCanJoinAllSpaces | NSWindowCollectionBehaviorFullScreenAuxiliary;
}
- (void)update:(NSMutableDictionary *)sample {
    if (!self.details) {
        self.details = [[TidyDetails alloc] initWithFrame:NSMakeRect(0, 0, 320, 658)];
        NSButton *menu = [NSButton buttonWithTitle:@"•••" target:self action:@selector(openMenu:)];
        menu.frame = NSMakeRect(274, 12, 34, 30);
        menu.bordered = NO;
        menu.toolTip = @"Tidy actions";
        [menu setAccessibilityLabel:menu.toolTip];
        [self.details addSubview:menu];
    }
    NSMutableArray *history = self.details.history;
    if (history.count && -[history.lastObject[@"time"] timeIntervalSinceNow] > 5) [history removeAllObjects];
    if (history.count == historyLimit) [history removeObjectAtIndex:0];
    sample[@"time"] = NSDate.date;
    [history.lastObject removeObjectForKey:@"processes"];
    [history addObject:sample];
    if (self.popover.shown) self.details.needsDisplay = YES;
    for (NSStatusItem *item in self.items) {
        NSStatusBarButton *button = item.button;
        Metric m = button.tag;
        NSString *top = m == Network ? sample[@"up"] : m == Disk ? @"SSD" : title(m);
        NSString *bottom = m == Network ? sample[@"down"] : pct([sample[title(m).lowercaseString] doubleValue]);
        NSString *description = m == Network ? [NSString stringWithFormat:@"Upload %@, download %@", speed([sample[@"upload"] doubleValue]), speed([sample[@"download"] doubleValue])] : [NSString stringWithFormat:@"%@ %@", top, bottom];
        if ([button.toolTip isEqualToString:description]) continue;
        button.image = badge(m, top, bottom);
        button.toolTip = description;
        [button setAccessibilityValue:description];
    }
}
- (void)dealloc {
    if (_keys) [NSEvent removeMonitor:_keys];
    [_popover close];
    [_hint orderOut:nil];
    for (NSStatusItem *item in _items) [NSStatusBar.systemStatusBar removeStatusItem:item];
}
@end

void *tidy_tray_new(void) { return (__bridge_retained void *)[TidyMonitor new]; }
void tidy_tray_drop(void *ptr) {
    TidyMonitor *monitor = CFBridgingRelease(ptr);
    [monitor resetQuit];
}
int tidy_tray_action(void *ptr) {
    TidyMonitor *monitor = (__bridge TidyMonitor *)ptr;
    int action = monitor.pending;
    monitor.pending = 0;
    return action;
}
int tidy_tray_panel(void *ptr) {
    TidyMonitor *monitor = (__bridge TidyMonitor *)ptr;
    return monitor.popover.shown ? (int)monitor.details.metric : 0;
}
void tidy_tray_update(void *ptr, const uint8_t *json, size_t len) {
    @autoreleasepool {
        NSData *data = [NSData dataWithBytes:json length:len];
        NSMutableDictionary *sample = [NSJSONSerialization JSONObjectWithData:data options:NSJSONReadingMutableContainers error:nil];
        if (sample) [(__bridge TidyMonitor *)ptr update:sample];
    }
}

@implementation TidyDetails
- (BOOL)isFlipped { return YES; }
- (instancetype)initWithFrame:(NSRect)frame {
    if ((self = [super initWithFrame:frame])) {
        _history = [NSMutableArray array];
        _clusters = coreTypes();
        _icons = [NSCache new];
        _icons.countLimit = 24;
        _processTips = [NSMutableArray array];
        for (int i = 0; i < 6; i++) {
            [self addToolTipRect:NSMakeRect(14, 502 + i * 25, 292, 25) owner:self userData:NULL];
        }
        self.wantsLayer = YES;
        _selection = [NSView new];
        _selection.wantsLayer = YES;
        _selection.layer.cornerRadius = 12;
        [self addSubview:_selection];
        NSMutableArray *buttons = [NSMutableArray array];
        for (Metric m = CPU; m <= Network; m++) {
            NSButton *tab = [NSButton buttonWithTitle:title(m) target:self action:@selector(selectTab:)];
            tab.frame = NSMakeRect(15 + (m - 1) * 57, 15, m == Network ? 80 : 57, 24);
            tab.tag = m;
            tab.bordered = NO;
            tab.font = [NSFont systemFontOfSize:12 weight:bold];
            [self addSubview:tab];
            [buttons addObject:tab];
        }
        _tabs = buttons;
        [self addTrackingArea:[[NSTrackingArea alloc] initWithRect:graph options:NSTrackingMouseMoved |
            NSTrackingMouseEnteredAndExited | NSTrackingActiveAlways owner:self userInfo:nil]];
    }
    return self;
}
- (void)selectTab:(NSButton *)sender { self.metric = sender.tag; }
- (NSString *)view:(NSView *)view stringForToolTip:(NSToolTipTag)tag point:(NSPoint)point userData:(void *)data {
    NSInteger i = floor((point.y - 502) / 25);
    return i >= 0 && i < (NSInteger)self.processTips.count ? self.processTips[i] : @"";
}
- (void)setMetric:(Metric)m {
    _metric = m;
    NSRect target = self.tabs[m - 1].frame;
    if (self.window.isVisible && !NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion) {
        [NSAnimationContext runAnimationGroup:^(NSAnimationContext *context) {
            context.duration = 0.18;
            self.selection.animator.frame = target;
        }];
    } else self.selection.frame = target;
    for (NSButton *tab in self.tabs) {
        tab.contentTintColor = tab.tag == m ? ink : muted;
        [tab setAccessibilitySelected:tab.tag == m];
    }
    self.inspected = nil;
    self.needsDisplay = YES;
}
- (CGFloat)step { return graph.size.width / MAX(30, self.history.count - 1); }
- (void)mouseExited:(NSEvent *)event { self.inspected = nil; [self setNeedsDisplayInRect:NSMakeRect(0, 167, 320, 120)]; }
- (void)mouseMoved:(NSEvent *)event {
    CGFloat x = [self convertPoint:event.locationInWindow fromView:nil].x;
    NSInteger index = (NSInteger)self.history.count - 1 - lround((NSMaxX(graph) - x) / self.step);
    self.inspected = index >= 0 && index < (NSInteger)self.history.count ? self.history[index] : nil;
    [self setNeedsDisplayInRect:NSMakeRect(0, 167, 320, 120)];
}
- (void)drawHistory {
    BOOL dual = self.metric >= Disk;
    NSString *key = @[@"", @"cpu", @"ram", @"write", @"upload"][self.metric];
    NSString *second = self.metric == Disk ? @"read" : @"download";
    NSUInteger idx = self.inspected ? [self.history indexOfObjectIdenticalTo:self.inspected] : NSNotFound;
    NSString *label = dual ? @"Transfer history" : @"Usage history";
    NSString *value = [NSString stringWithFormat:@"Last %lds", (long)MAX(30, round(-[self.history.firstObject[@"time"] timeIntervalSinceNow]))];
    if (idx != NSNotFound) {
        label = [NSString stringWithFormat:@"%lds ago", (long)round(-[self.inspected[@"time"] timeIntervalSinceNow])];
        double v = [self.inspected[key] doubleValue];
        value = dual ? [NSString stringWithFormat:@"↑ %@   ↓ %@", speed(v), speed([self.inspected[second] doubleValue])] : pct(v);
    }
    text(label, 16, 184, 130, 13, bold, ink, left);
    text(value, 90, 184, 214, 11, bold, idx == NSNotFound ? muted : ink, right);
    box(NSInsetRect(graph, -5, -5), 11, [ink colorWithAlphaComponent:0.035]);
    for (int i = 1; i <= 3; i++) box(NSMakeRect(16, 202 + i * 19, 288, 0.5), 0, [ink colorWithAlphaComponent:0.09]);
    CGFloat step = self.step;
    CGFloat x0 = NSMaxX(graph) - (self.history.count - 1) * step;
    CGFloat base = dual ? NSMidY(graph) : NSMaxY(graph);
    double peak = dual ? 1 : 100;
    if (dual) for (NSDictionary *s in self.history) peak = MAX(peak, MAX([s[key] doubleValue], [s[second] doubleValue]));
    for (int i = 0; i < (dual ? 2 : 1); i++) {
        NSColor *color = dual && !i ? red : self.metric == RAM ? NSColor.systemIndigoColor : blue;
        NSBezierPath *line = [NSBezierPath bezierPath];
        CGFloat height = dual ? (i ? -37 : 37) : 75;
        CGFloat x = x0;
        NSPoint dot = NSZeroPoint;
        NSUInteger cursor = idx == NSNotFound ? self.history.count - 1 : idx;
        NSUInteger j = 0;
        for (NSDictionary *s in self.history) {
            NSPoint p = NSMakePoint(x, base - [s[i ? second : key] doubleValue] / peak * height);
            if (j++ == cursor) dot = p;
            if (line.isEmpty) [line moveToPoint:p];
            else {
                // Horizontal tangents keep the curve within the two measured values.
                CGFloat mid = x - step / 2;
                [line curveToPoint:p controlPoint1:NSMakePoint(mid, line.currentPoint.y) controlPoint2:NSMakePoint(mid, p.y)];
            }
            x += step;
        }
        [color setStroke]; line.lineWidth = 1.6; line.lineJoinStyle = NSLineJoinStyleRound; [line stroke];
        [line lineToPoint:NSMakePoint(NSMaxX(graph), base)];
        [line lineToPoint:NSMakePoint(x0, base)];
        [line closePath];
        if (line.bounds.size.height > 0 && line.bounds.size.width > 0) {
            NSGradient *fill = [[NSGradient alloc] initWithStartingColor:[color colorWithAlphaComponent:0.40]
                endingColor:[color colorWithAlphaComponent:0.025]];
            [fill drawInBezierPath:line angle:i ? -90 : 90];
        }
        box(NSMakeRect(dot.x-3, dot.y-3, 6, 6), 3, color);
    }
    if (idx != NSNotFound) box(NSMakeRect(x0 + idx * step, 202, 1, 76), 0, muted);
}
- (void)drawRect:(NSRect)dirty {
    NSDictionary *s = self.history.lastObject;
    if (!s || !self.metric) return;
    box(NSMakeRect(12, 12, 257, 30), 15, [ink colorWithAlphaComponent:0.055]);
    self.selection.layer.backgroundColor = [ink colorWithAlphaComponent:0.14].CGColor;
    box(NSMakeRect(276, 12, 30, 30), 15, [ink colorWithAlphaComponent:0.055]);
    [self drawHistory];
    if (NSContainsRect(NSMakeRect(0, 166, 320, 122), dirty)) return;
    switch (self.metric) {
    case CPU: {
        double cpu = [s[@"cpu"] doubleValue];
        ring(@"CPU", cpu, @[s[@"system"], s[@"user"]], @[red, blue]);
        NSArray *cores = s[@"cores"];
        double efficiency = 0, performance = 0;
        NSInteger e = 0, p = 0;
        for (NSUInteger i = 0; i < cores.count; i++) {
            switch ([self.clusters[@(i)] intValue]) {
                case 'E': efficiency += [cores[i] doubleValue]; e++; break;
                case 'P': performance += [cores[i] doubleValue]; p++; break;
            }
        }
        BOOL split = e && p && e + p == (NSInteger)cores.count;
        if (split) {
            summary([NSString stringWithFormat:@"%ld efficiency cores", e], pct(efficiency / e), 61);
            summary([NSString stringWithFormat:@"%ld performance cores", p], pct(performance / p), 99);
        } else summary(@"Logical cores", [@(cores.count) stringValue], 77);
        summary(@"Uptime", uptime(), split ? 137 : 119);
        CGFloat w = 292.0 / MAX(cores.count, 1);
        for (NSUInteger i = 0; i < cores.count; i++) {
            CGFloat h = MAX(1, [cores[i] doubleValue] * 0.28);
            NSColor *color = split && [self.clusters[@(i)] intValue] == 'P' ? NSColor.systemIndigoColor : teal;
            box(NSMakeRect(16 + w*i, 291, w - 4, 28), 3, [color colorWithAlphaComponent:0.12]);
            box(NSMakeRect(16 + w*i, 319 - h, w - 4, h), 2, color);
        }
        row(@"System", pct([s[@"system"] doubleValue]), 339, red);
        row(@"User", pct([s[@"user"] doubleValue]), 361, blue);
        row(@"Idle", pct(100 - cpu), 383, muted);
        heading(@"Average load", 410);
        for (int i = 0; i < 3; i++) {
            text(@[@"1 minute", @"5 minutes", @"15 minutes"][i], 16 + 96*i, 438, 96, 11, reg, muted, center);
            text([NSString stringWithFormat:@"%.2f", [s[@"load"][i] doubleValue]], 16 + 96*i, 457, 96, 16, bold, ink, center);
        }
        break;
    }
    case RAM: {
        double used = [s[@"used"] doubleValue], total = [s[@"memory"] doubleValue];
        double wired = [s[@"wired"] doubleValue], compressed = [s[@"compressed"] doubleValue];
        double app = MAX(0, used - wired - compressed), scale = 100 / MAX(total, 1);
        NSArray *colors = @[blue, orange, NSColor.systemPinkColor];
        ring(@"RAM", [s[@"ram"] doubleValue], @[@(app * scale), @(wired * scale), @(compressed * scale)], colors);
        summary(@"Memory used", bytes(used, YES), 61);
        summary(@"Memory pressure", @{@1:@"Normal", @2:@"Warning", @4:@"Critical"}[s[@"pressure"]] ?: @"Unavailable", 99);
        summary(@"Swap used", s[@"swap"] == NSNull.null ? @"Unavailable" : bytes([s[@"swap"] doubleValue], YES), 137);
        heading(@"Memory", 301);
        text(bytes(total, YES), 160, 301, 144, 12, bold, ink, right);
        CGFloat x = 16;
        box(NSMakeRect(16, 328, 288, 8), 2, [muted colorWithAlphaComponent:0.2]);
        for (int i = 0; i < 3; i++) {
            CGFloat w = [@[@(app), @(wired), @(compressed)][i] doubleValue] * scale * 2.88;
            box(NSMakeRect(x, 328, w, 8), 0, colors[i]); x += w;
        }
        row(@"App memory", bytes(app, YES), 358, colors[0]);
        row(@"Wired", bytes(wired, YES), 386, colors[1]);
        row(@"Compressed", bytes(compressed, YES), 414, colors[2]);
        row(@"Available", bytes(total - used, YES), 442, muted);
        break;
    }
    case Disk: {
        double capacity = [s[@"capacity"] doubleValue], freeSpace = [s[@"free"] doubleValue];
        ring(@"Used", [s[@"disk"] doubleValue], @[s[@"disk"]], @[blue]);
        summary(@"Available", bytes(freeSpace, NO), 61);
        summary(@"Used", bytes(capacity - freeSpace, NO), 99);
        summary(@"Startup disk", bytes(capacity, NO), 137);
        heading(@"Disk activity", 302);
        if (s[@"io"] == NSNull.null) { row(@"I/O counters", @"Unavailable", 338, nil); break; }
        row(@"Write", speed([s[@"write"] doubleValue]), 335, red);
        row(@"Read", speed([s[@"read"] doubleValue]), 360, blue);
        heading(@"Device totals", 390);
        row(@"Written", bytes([s[@"io"][1] doubleValue], NO), 422, red);
        row(@"Read", bytes([s[@"io"][0] doubleValue], NO), 448, blue);
        break;
    }
    case Network: {
        for (int i = 0; i < 2; i++) {
            NSColor *color = i ? blue : red;
            CGFloat y = 78 + i * 60;
            box(NSMakeRect(16, y - 19, 38, 38), 9, [color colorWithAlphaComponent:0.12]);
            text(i ? @"↓" : @"↑", 16, y, 38, 21, bold, color, center);
            text(speed([s[i ? @"download" : @"upload"] doubleValue]), 66, y - 7, 234, 20, bold, color, left);
            text(i ? @"Download" : @"Upload", 66, y + 13, 220, 12, reg, muted, left);
        }
        heading(@"Interface totals", 302);
        row(@"Uploaded", bytes([s[@"sent"] doubleValue], NO), 335, red);
        row(@"Downloaded", bytes([s[@"received"] doubleValue], NO), 360, blue);
        heading(@"Local connection", 390);
        NSArray *interfaces = s[@"interfaces"];
        row(@"Interfaces", interfaces.count ? [interfaces componentsJoinedByString:@", "] : @"None active", 422, nil);
        double peak = 0;
        for (NSDictionary *point in self.history) peak = MAX(peak, [point[@"download"] doubleValue]);
        row(@"Peak download", speed(peak), 448, blue);
        break;
    }
    }
    box(NSMakeRect(16, 473, 288, 0.5), 0, NSColor.separatorColor);
    heading(@"Top processes", 488);
    text(@[@"", @"CPU", @"Memory", @"Read + write", @"↑ Send     ↓ Receive"][self.metric], 151, 488, 153, 11, bold, muted, right);
    id rows = s[@"processes"];
    [self.processTips removeAllObjects];
    if ([s[@"panel"] integerValue] != self.metric || rows == NSNull.null) {
        text(@"Measuring…", 16, 530, 288, 13, reg, muted, center);
    } else if (![rows count]) {
        text(@"No activity recorded", 16, 530, 288, 13, reg, muted, center);
    } else {
        int i = 0;
        for (NSArray *entry in rows) {
            CGFloat y = 514 + i * 25;
            pid_t pid = [entry.lastObject intValue];
            NSRunningApplication *app = [NSRunningApplication runningApplicationWithProcessIdentifier:pid];
            NSString *path = app.executableURL.path;
            if (!path && pid > 0) {
                char buffer[PROC_PIDPATHINFO_MAXSIZE];
                if (proc_pidpath(pid, buffer, sizeof(buffer)) > 0) path = [NSString stringWithUTF8String:buffer];
            }
            NSString *executable = path.lastPathComponent ?: entry[0];
            NSString *name = app.localizedName.length ? app.localizedName : executable;
            NSString *detail = [name isEqualToString:executable] ? name : [NSString stringWithFormat:@"%@ (%@)", name, executable];
            [self.processTips addObject:[NSString stringWithFormat:@"%@ · PID %d", detail, pid]];
            // Helpers nested inside a bundle use the outer application's icon.
            NSRange bundle = [path ?: @"" rangeOfString:@".app/Contents/" options:NSCaseInsensitiveSearch];
            NSString *source = bundle.length ? [path substringToIndex:bundle.location + 4] : path;
            NSImage *icon = source ? [self.icons objectForKey:source] : nil;
            if (!icon) {
                if (bundle.length) icon = [NSWorkspace.sharedWorkspace iconForFile:source];
                if (!icon) icon = app.icon;
                if (icon && source) [self.icons setObject:icon forKey:source];
            }
            if (icon) {
                [icon drawInRect:NSMakeRect(15, y-10, 20, 20) fromRect:NSZeroRect operation:NSCompositingOperationSourceOver fraction:1 respectFlipped:YES hints:nil];
            } else {
                box(NSMakeRect(16, y-8, 17, 17), 5, [muted colorWithAlphaComponent:0.15]);
                text(@">_", 16, y, 17, 9, bold, muted, center);
            }
            BOOL net = self.metric == Network;
            text(name, 41, y, net ? 104 : 155, 12.5, reg, ink, left);
            double v = [entry[1] doubleValue];
            if (net) {
                text(speed(v), 148, y, 76, 11, bold, red, right);
                text(speed([entry[2] doubleValue]), 226, y, 78, 11, bold, blue, right);
            } else {
                NSString *value = self.metric == CPU ? [NSString stringWithFormat:@"%.1f%%", v] : self.metric == RAM ? bytes(v, YES) : speed(v);
                text(value, 200, y, 104, 12.5, bold, ink, right);
            }
            i++;
        }
    }
}
@end
