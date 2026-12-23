package com.wdvx.player;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.media.MediaMetadata;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.os.IBinder;
import android.os.PowerManager;
import java.util.concurrent.ConcurrentLinkedQueue;

public final class PlaybackService extends Service {
    private static final String CHANNEL = "playback";
    private static final int NOTICE = 1;
    private static final long SEEK = 1_000_000;
    private static final long ACTIONS = PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE
            | PlaybackState.ACTION_PLAY_PAUSE | PlaybackState.ACTION_SKIP_TO_NEXT
            | PlaybackState.ACTION_SKIP_TO_PREVIOUS | PlaybackState.ACTION_SEEK_TO | PlaybackState.ACTION_STOP;
    private static Media media;

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int id) {
        if (media == null) {
            stopSelf();
            return START_NOT_STICKY;
        }
        media.service = this;
        startForeground(NOTICE, media.notification());
        media.applyNotification();
        if (intent != null && intent.hasExtra("command")) {
            media.commands.add(intent.getLongExtra("command", -1));
        }
        return START_NOT_STICKY;
    }

    @Override
    public void onDestroy() {
        if (media != null && media.service == this) {
            media.service = null;
            media.starting = false;
        }
        super.onDestroy();
    }

    static final class Media {
        private final Context context;
        private final NotificationManager notifications;
        private final AudioManager audio;
        private final AudioFocusRequest focus;
        private final PowerManager.WakeLock wake;
        private final MediaSession session;
        private final PendingIntent openPlayer;
        private final ConcurrentLinkedQueue<Long> commands = new ConcurrentLinkedQueue<>();
        private PlaybackService service;
        private int state = PlaybackState.STATE_NONE;
        private boolean starting;
        private String title = "";
        private String artist = "";
        private Bitmap artwork;

        Media(Context activity) {
            context = activity.getApplicationContext();
            notifications = context.getSystemService(NotificationManager.class);
            audio = context.getSystemService(AudioManager.class);
            notifications.createNotificationChannel(new NotificationChannel(
                    CHANNEL, "Music playback", NotificationManager.IMPORTANCE_LOW));
            focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                    .setAudioAttributes(new AudioAttributes.Builder()
                            .setUsage(AudioAttributes.USAGE_MEDIA)
                            .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                            .build())
                    .setWillPauseWhenDucked(true)
                    .setOnAudioFocusChangeListener(change -> {
                        if (change < 0) commands.add(2L);
                    })
                    .build();
            wake = context.getSystemService(PowerManager.class)
                    .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "wdvx:music");
            openPlayer = PendingIntent.getActivity(context, 0, new Intent(context, WdvxActivity.class),
                    PendingIntent.FLAG_IMMUTABLE);
            session = new MediaSession(context, "wdvx");
            session.setSessionActivity(openPlayer);
            session.setCallback(new MediaSession.Callback() {
                @Override public void onPlay() { commands.add(1L); }
                @Override public void onPause() { commands.add(2L); }
                @Override public void onStop() { commands.add(5L); }
                @Override public void onSkipToNext() { commands.add(3L); }
                @Override public void onSkipToPrevious() { commands.add(4L); }
                @Override public void onSeekTo(long position) {
                    if (position >= 0 && position < Long.MAX_VALUE - SEEK) commands.add(SEEK + position);
                }
            });
            media = this;
        }

        long nextCommand() {
            Long command = commands.poll();
            return command == null ? -1 : command;
        }

        void track(String title, String artist, String album, String image, long duration) {
            this.title = title;
            this.artist = artist;
            artwork = image.isEmpty() ? null : BitmapFactory.decodeFile(image);
            session.setMetadata(new MediaMetadata.Builder()
                    .putString(MediaMetadata.METADATA_KEY_TITLE, title)
                    .putString(MediaMetadata.METADATA_KEY_ARTIST, artist)
                    .putString(MediaMetadata.METADATA_KEY_ALBUM, album)
                    .putLong(MediaMetadata.METADATA_KEY_DURATION, duration)
                    .putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, artwork)
                    .build());
            if (service != null) applyNotification();
        }

        void status(int status, long position) {
            int next = status < 0 ? PlaybackState.STATE_NONE
                    : status == 0 ? PlaybackState.STATE_PAUSED : PlaybackState.STATE_PLAYING;
            session.setPlaybackState(new PlaybackState.Builder()
                    .setActions(ACTIONS)
                    .setState(next, position, next == PlaybackState.STATE_PLAYING ? 1f : 0f)
                    .build());
            if (state == next) return;
            state = next;
            session.setActive(next != PlaybackState.STATE_NONE);
            if (next == PlaybackState.STATE_PLAYING) {
                if (audio.requestAudioFocus(focus) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED
                        && service == null) {
                    commands.add(2L);
                    return;
                }
                if (!wake.isHeld()) wake.acquire();
                if (service == null && !starting) {
                    try {
                        context.startForegroundService(new Intent(context, PlaybackService.class));
                        starting = true;
                    } catch (IllegalStateException denied) {
                        commands.add(2L);
                    }
                }
            } else {
                releaseAudio();
            }
            if (service != null) applyNotification();
        }

        private PendingIntent action(int command) {
            return PendingIntent.getService(context, command,
                    new Intent(context, PlaybackService.class).putExtra("command", (long) command),
                    PendingIntent.FLAG_IMMUTABLE);
        }

        private Notification notification() {
            boolean playing = state == PlaybackState.STATE_PLAYING;
            return new Notification.Builder(context, CHANNEL)
                    .setSmallIcon(android.R.drawable.ic_media_play)
                    .setContentTitle(title.isEmpty() ? "wdvx" : title)
                    .setContentText(artist)
                    .setLargeIcon(artwork)
                    .setContentIntent(openPlayer)
                    .setVisibility(Notification.VISIBILITY_PUBLIC)
                    .setOnlyAlertOnce(true)
                    .setOngoing(playing)
                    .addAction(new Notification.Action.Builder(android.R.drawable.ic_media_previous,
                            "Previous", action(4)).build())
                    .addAction(new Notification.Action.Builder(playing ? android.R.drawable.ic_media_pause
                            : android.R.drawable.ic_media_play, playing ? "Pause" : "Play", action(playing ? 2 : 1)).build())
                    .addAction(new Notification.Action.Builder(android.R.drawable.ic_media_next,
                            "Next", action(3)).build())
                    .setStyle(new Notification.MediaStyle().setMediaSession(session.getSessionToken())
                            .setShowActionsInCompactView(0, 1, 2))
                    .build();
        }

        private void applyNotification() {
            if (service == null) return;
            if (state == PlaybackState.STATE_PLAYING) {
                service.startForeground(NOTICE, notification());
            } else if (state == PlaybackState.STATE_PAUSED) {
                service.stopForeground(STOP_FOREGROUND_DETACH);
                notifications.notify(NOTICE, notification());
            } else {
                service.stopForeground(STOP_FOREGROUND_REMOVE);
                service.stopSelf();
            }
        }

        private void releaseAudio() {
            audio.abandonAudioFocusRequest(focus);
            if (wake.isHeld()) wake.release();
        }

        void close() {
            releaseAudio();
            media = null;
            session.release();
            notifications.cancel(NOTICE);
            context.stopService(new Intent(context, PlaybackService.class));
        }
    }
}
