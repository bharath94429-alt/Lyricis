#import <Foundation/Foundation.h>
#import <dlfcn.h>

typedef void (*MRGetNowPlayingInfoFn)(dispatch_queue_t, void (^)(NSDictionary *));
typedef void (*MRGetNowPlayingClientFn)(dispatch_queue_t, void (^)(id));
typedef void (*MRGetIsPlayingFn)(dispatch_queue_t, void (^)(BOOL));
typedef BOOL (*MRSendCommandFn)(unsigned int, NSDictionary *);
typedef void (*MRSetElapsedTimeFn)(double);

static void *g_mr_handle = NULL;
static MRGetNowPlayingInfoFn g_get_info = NULL;
static MRGetNowPlayingClientFn g_get_client = NULL;
static MRGetIsPlayingFn g_get_is_playing = NULL;
static MRSendCommandFn g_send_cmd = NULL;
static MRSetElapsedTimeFn g_set_elapsed = NULL;

static void ensure_mr_loaded(void) {
    if (g_mr_handle != NULL) {
        return;
    }
    g_mr_handle = dlopen("/System/Library/PrivateFrameworks/MediaRemote.framework/MediaRemote", RTLD_NOW);
    if (!g_mr_handle) {
        return;
    }
    g_get_info = (MRGetNowPlayingInfoFn)dlsym(g_mr_handle, "MRMediaRemoteGetNowPlayingInfo");
    g_get_client = (MRGetNowPlayingClientFn)dlsym(g_mr_handle, "MRMediaRemoteGetNowPlayingClient");
    g_get_is_playing = (MRGetIsPlayingFn)dlsym(g_mr_handle, "MRMediaRemoteGetNowPlayingApplicationIsPlaying");
    g_send_cmd = (MRSendCommandFn)dlsym(g_mr_handle, "MRMediaRemoteSendCommand");
    g_set_elapsed = (MRSetElapsedTimeFn)dlsym(g_mr_handle, "MRMediaRemoteSetElapsedTime");
}

static NSString *safe_string(id val) {
    if ([val isKindOfClass:[NSString class]]) {
        return (NSString *)val;
    }
    return nil;
}

static NSNumber *safe_number(id val) {
    if ([val isKindOfClass:[NSNumber class]]) {
        return (NSNumber *)val;
    }
    return nil;
}

static NSString *g_last_art_sig = nil;

static NSUInteger quick_art_hash(NSData *data) {
    const uint8_t *bytes = (const uint8_t *)data.bytes;
    NSUInteger len = data.length;
    NSUInteger h = 1469598103934665603ULL ^ len;
    NSUInteger step = len > 256 ? (len / 64) : 1;
    for (NSUInteger i = 0; i < len; i += step) {
        h ^= bytes[i];
        h *= 1099511628211ULL;
    }
    return h;
}

static void emit_json(NSDictionary *dict) {
    @autoreleasepool {
        NSError *err = nil;
        NSData *data = [NSJSONSerialization dataWithJSONObject:dict options:0 error:&err];
        if (!data || err) {
            fwrite("{}\n", 1, 3, stdout);
            fflush(stdout);
            return;
        }
        fwrite(data.bytes, 1, data.length, stdout);
        fwrite("\n", 1, 1, stdout);
        fflush(stdout);
    }
}

void needle_mr_poll_once(void) {
    @autoreleasepool {
        ensure_mr_loaded();
        if (!g_get_info) {
            emit_json(@{});
            return;
        }

        __block NSDictionary *capturedInfo = nil;
        __block NSString *bundleID = nil;
        __block NSString *parentBundleID = nil;
        __block BOOL isPlaying = NO;
        __block BOOL gotIsPlaying = NO;

        dispatch_group_t grp = dispatch_group_create();
        dispatch_queue_t q = dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0);

        dispatch_group_enter(grp);
        g_get_info(q, ^(NSDictionary *info) {
            capturedInfo = [info copy];
            dispatch_group_leave(grp);
        });

        if (g_get_client) {
            dispatch_group_enter(grp);
            g_get_client(q, ^(id client) {
                if (client) {
                    @try {
                        id b1 = [client valueForKey:@"bundleIdentifier"];
                        id b2 = [client valueForKey:@"parentApplicationBundleIdentifier"];
                        bundleID = safe_string(b1);
                        parentBundleID = safe_string(b2);
                    } @catch (NSException *ex) {
                        (void)ex;
                    }
                }
                dispatch_group_leave(grp);
            });
        }

        if (g_get_is_playing) {
            dispatch_group_enter(grp);
            g_get_is_playing(q, ^(BOOL playing) {
                isPlaying = playing;
                gotIsPlaying = YES;
                dispatch_group_leave(grp);
            });
        }

        dispatch_group_wait(grp, dispatch_time(DISPATCH_TIME_NOW, (int64_t)(1.5 * NSEC_PER_SEC)));

        if (!capturedInfo || capturedInfo.count == 0) {
            emit_json(@{});
            return;
        }

        NSMutableDictionary *out = [NSMutableDictionary dictionary];
        NSString *title = safe_string(capturedInfo[@"kMRMediaRemoteNowPlayingInfoTitle"]);
        NSString *artist = safe_string(capturedInfo[@"kMRMediaRemoteNowPlayingInfoArtist"]);
        NSString *album = safe_string(capturedInfo[@"kMRMediaRemoteNowPlayingInfoAlbum"]);
        NSString *contentId = safe_string(capturedInfo[@"kMRMediaRemoteNowPlayingInfoContentItemIdentifier"]);
        NSNumber *duration = safe_number(capturedInfo[@"kMRMediaRemoteNowPlayingInfoDuration"]);
        NSNumber *elapsed = safe_number(capturedInfo[@"kMRMediaRemoteNowPlayingInfoElapsedTime"]);
        NSNumber *rate = safe_number(capturedInfo[@"kMRMediaRemoteNowPlayingInfoPlaybackRate"]);
        NSNumber *isExplicit = safe_number(capturedInfo[@"kMRMediaRemoteNowPlayingInfoIsExplicitTrack"]);
        id tsVal = capturedInfo[@"kMRMediaRemoteNowPlayingInfoTimestamp"];
        id artVal = capturedInfo[@"kMRMediaRemoteNowPlayingInfoArtworkData"];
        NSString *artMime = safe_string(capturedInfo[@"kMRMediaRemoteNowPlayingInfoArtworkMIMEType"]);

        if (title) out[@"title"] = title;
        if (artist) out[@"artist"] = artist;
        if (album) out[@"album"] = album;
        if (contentId) out[@"contentItemIdentifier"] = contentId;
        if (bundleID) out[@"bundleIdentifier"] = bundleID;
        if (parentBundleID) out[@"parentApplicationBundleIdentifier"] = parentBundleID;
        if (duration) out[@"duration"] = duration;
        if (elapsed) out[@"elapsedTime"] = elapsed;
        if (rate) out[@"playbackRate"] = rate;
        if (isExplicit) out[@"isExplicit"] = @([isExplicit boolValue]);
        if (gotIsPlaying) {
            out[@"playing"] = @(isPlaying);
        } else if (rate) {
            out[@"playing"] = @([rate doubleValue] > 0.01);
        }
        if ([tsVal isKindOfClass:[NSDate class]]) {
            out[@"timestamp"] = @([(NSDate *)tsVal timeIntervalSince1970]);
        }
        if ([artVal isKindOfClass:[NSData class]]) {
            NSData *artData = (NSData *)artVal;
            if (artData.length > 0 && artData.length < 4 * 1024 * 1024) {
                NSString *trackSig = [NSString stringWithFormat:@"%@|%@|%lu|%lu",
                    title ?: @"", artist ?: @"", (unsigned long)artData.length, (unsigned long)quick_art_hash(artData)];
                if (![trackSig isEqualToString:g_last_art_sig]) {
                    g_last_art_sig = trackSig;
                    out[@"artworkData"] = [artData base64EncodedStringWithOptions:0];
                    if (artMime) out[@"artworkMimeType"] = artMime;
                }
            }
        }

        emit_json(out);
    }
}

int needle_mr_send_command(int cmd) {
    ensure_mr_loaded();
    if (!g_send_cmd) {
        return 0;
    }
    return g_send_cmd((unsigned int)cmd, nil) ? 1 : 0;
}

void needle_mr_set_elapsed(double secs) {
    ensure_mr_loaded();
    if (g_set_elapsed) {
        g_set_elapsed(secs);
    }
}

void needle_mr_run_stdio_loop(void) {
    char buf[256];
    while (fgets(buf, sizeof(buf), stdin) != NULL) {
        if (strncmp(buf, "QUIT", 4) == 0) {
            break;
        } else if (strncmp(buf, "CMD ", 4) == 0) {
            int cmd = atoi(buf + 4);
            int ok = needle_mr_send_command(cmd);
            fprintf(stdout, "{\"cmd\":%d}\n", ok);
            fflush(stdout);
        } else if (strncmp(buf, "SEEK ", 5) == 0) {
            double sec = strtod(buf + 5, NULL);
            needle_mr_set_elapsed(sec);
            fputs("{\"seek\":1}\n", stdout);
            fflush(stdout);
        } else {
            needle_mr_poll_once();
        }
    }
}
