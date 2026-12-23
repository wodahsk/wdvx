package com.wdvx.player;

import android.Manifest;
import android.app.NativeActivity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.provider.Settings;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import java.io.File;
import java.io.IOException;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.atomic.AtomicBoolean;

public final class WdvxActivity extends NativeActivity {
    private static final int PICK_DOCUMENTS = 17;
    private CompletableFuture<Intent> picker;
    private Documents documents;
    private volatile int[] insets = new int[4];
    private final AtomicBoolean back = new AtomicBoolean();
    private volatile PlaybackService.Media media;
    private boolean darkBars;

    @Override
    public void onCreate(Bundle state) {
        documents = new Documents(this);
        super.onCreate(state);
        getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
        View decor = getWindow().getDecorView();
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
        } else {
            decor.setSystemUiVisibility(View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                    | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
        }
        decor.setOnApplyWindowInsetsListener((view, windowInsets) -> {
            if (Build.VERSION.SDK_INT >= 30) {
                var edges = windowInsets.getInsets(WindowInsets.Type.systemBars()
                        | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
                insets = new int[] {edges.left, edges.top, edges.right, edges.bottom};
            } else {
                insets = new int[] {windowInsets.getSystemWindowInsetLeft(), windowInsets.getSystemWindowInsetTop(),
                        windowInsets.getSystemWindowInsetRight(), windowInsets.getSystemWindowInsetBottom()};
            }
            return view.onApplyWindowInsets(windowInsets);
        });
        darkBars = darkTheme();
        updateSystemBars();
        decor.requestApplyInsets();
    }

    @Override
    public void onConfigurationChanged(Configuration configuration) {
        super.onConfigurationChanged(configuration);
        updateSystemBars();
    }

    private boolean darkTheme() {
        return (getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK)
                == Configuration.UI_MODE_NIGHT_YES;
    }

    private void updateSystemBars() {
        if (Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController controller = getWindow().getInsetsController();
            if (controller != null) {
                int appearance = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
                        | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
                controller.setSystemBarsAppearance(darkBars ? 0 : appearance, appearance);
            }
        } else {
            View decor = getWindow().getDecorView();
            int light = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
            int current = decor.getSystemUiVisibility();
            decor.setSystemUiVisibility(darkBars ? current & ~light : current | light);
        }
    }

    public void systemBarTheme(boolean dark) {
        runOnUiThread(() -> {
            darkBars = dark;
            updateSystemBars();
        });
    }

    public int[] screenInsets() {
        int[] edges = insets;
        return new int[] {edges[0], edges[1], edges[2], edges[3], darkTheme() ? 1 : 0};
    }

    @Override
    public void onBackPressed() {
        back.set(true);
    }

    public boolean takeBack() {
        return back.getAndSet(false);
    }

    public void backgroundApp() {
        runOnUiThread(() -> moveTaskToBack(true));
    }

    public String cachePath() {
        return getCacheDir().getAbsolutePath();
    }

    public String ffmpegPath() {
        return new File(getApplicationInfo().nativeLibraryDir, "libwdvx_ffmpeg.so").getAbsolutePath();
    }

    public void enableMedia(boolean enabled) {
        runOnUiThread(() -> {
            if (enabled && media == null && !isDestroyed()) {
                media = new PlaybackService.Media(this);
            } else if (!enabled && media != null) {
                media.close();
                media = null;
            }
        });
    }

    public long nextMediaCommand() {
        var session = media;
        return session == null ? -1 : session.nextCommand();
    }

    public void mediaTrack(String title, String artist, String album, String artwork, long duration) {
        runOnUiThread(() -> {
            if (media != null) media.track(title, artist, album, artwork, duration);
        });
    }

    public void mediaStatus(int status, long position) {
        runOnUiThread(() -> {
            if (media != null) media.status(status, position);
        });
    }

    public String[] choose(int kind, String extensions, String source) throws Exception {
        Intent intent;
        if (kind == Documents.MUSIC_FOLDER || kind == Documents.OUTPUT_FOLDER) {
            intent = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE);
        } else if (kind == Documents.SAVE_FILE) {
            intent = new Intent(Intent.ACTION_CREATE_DOCUMENT)
                    .addCategory(Intent.CATEGORY_OPENABLE)
                    .setType("application/zip")
                    .putExtra("source", source)
                    .putExtra(Intent.EXTRA_TITLE, new File(source).getName());
        } else {
            intent = new Intent(Intent.ACTION_OPEN_DOCUMENT)
                    .addCategory(Intent.CATEGORY_OPENABLE)
                    .setType("*/*")
                    .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, kind == Documents.MULTIPLE_FILES);
        }
        var response = new CompletableFuture<Intent>();
        runOnUiThread(() -> {
            if (picker != null || isFinishing() || isDestroyed()) {
                response.completeExceptionally(new IOException("The Android file picker is unavailable"));
                return;
            }
            picker = response;
            try {
                startActivityForResult(intent, PICK_DOCUMENTS);
            } catch (RuntimeException failure) {
                picker = null;
                response.completeExceptionally(failure);
            }
        });
        Intent selected = response.get();
        return selected == null ? null : documents.handleSelection(kind, selected);
    }

    public boolean storageReady() {
        if (Build.VERSION.SDK_INT >= 30) {
            return Environment.isExternalStorageManager();
        }
        return checkSelfPermission(Manifest.permission.READ_EXTERNAL_STORAGE)
                == PackageManager.PERMISSION_GRANTED;
    }

    public void requestStorage() {
        runOnUiThread(() -> {
            if (Build.VERSION.SDK_INT >= 30) {
                Intent settings = new Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                        Uri.parse("package:" + getPackageName()));
                try {
                    startActivity(settings);
                } catch (RuntimeException unavailable) {
                    startActivity(new Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION));
                }
            } else {
                requestPermissions(new String[] {
                        Manifest.permission.READ_EXTERNAL_STORAGE, Manifest.permission.WRITE_EXTERNAL_STORAGE
                }, 23);
            }
        });
    }

    @Override
    protected void onActivityResult(int request, int result, Intent intent) {
        super.onActivityResult(request, result, intent);
        if (request == PICK_DOCUMENTS && picker != null) {
            var response = picker;
            picker = null;
            response.complete(result == RESULT_OK ? intent : null);
        }
    }

    @Override
    protected void onDestroy() {
        if (media != null) {
            media.close();
            media = null;
        }
        if (picker != null) {
            picker.complete(null);
            picker = null;
        }
        super.onDestroy();
    }
}
