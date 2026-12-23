package com.wdvx.player;

import android.content.ContentResolver;
import android.content.Intent;
import android.net.Uri;
import android.provider.DocumentsContract;
import java.io.File;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Locale;

final class Documents {
    static final int MULTIPLE_FILES = 1;
    static final int MUSIC_FOLDER = 2;
    static final int OUTPUT_FOLDER = 3;
    static final int SAVE_FILE = 4;
    private static final String PROVIDER = "com.android.externalstorage.documents";

    private final ContentResolver resolver;

    Documents(WdvxActivity activity) {
        resolver = activity.getContentResolver();
    }

    String[] handleSelection(int kind, Intent selection) throws IOException {
        Uri uri = selection.getData();
        if (kind == SAVE_FILE) {
            write(uri, new File(selection.getStringExtra("source")));
            return new String[] {uri.toString()};
        }
        if (kind == MULTIPLE_FILES && selection.getClipData() != null) {
            var items = selection.getClipData();
            var paths = new ArrayList<String>();
            for (int index = 0; index < items.getItemCount(); index++) {
                paths.add(resolve(items.getItemAt(index).getUri()));
            }
            return paths.toArray(new String[0]);
        }
        return new String[] {resolve(uri)};
    }

    // Android hands out document URIs; with all-files access their shared-storage path is usable directly.
    private static String resolve(Uri uri) throws IOException {
        if (uri == null || !"content".equals(uri.getScheme()) || !PROVIDER.equals(uri.getAuthority())) {
            throw new IOException("Choose a folder in this device's storage");
        }
        String id;
        try {
            id = uri.getPathSegments().contains("tree")
                    ? DocumentsContract.getTreeDocumentId(uri)
                    : DocumentsContract.getDocumentId(uri);
        } catch (IllegalArgumentException invalid) {
            throw new IOException("Choose a folder in this device's storage", invalid);
        }
        int colon = id.indexOf(':');
        if (colon < 0) throw new IOException("Choose a folder in this device's storage");
        String volume = id.substring(0, colon).toLowerCase(Locale.ROOT);
        if (!volume.equals("primary") && !volume.equals("home")) {
            throw new IOException("Choose a folder in this device's storage");
        }
        File base = android.os.Environment.getExternalStorageDirectory().getCanonicalFile();
        File path = new File(base, id.substring(colon + 1)).getCanonicalFile();
        if (!path.getPath().equals(base.getPath()) && !path.getPath().startsWith(base.getPath() + File.separator)) {
            throw new IOException("Choose a folder in this device's storage");
        }
        return path.getAbsolutePath();
    }

    private void write(Uri uri, File source) throws IOException {
        if (uri == null) throw new IOException("Couldn't create " + source.getName());
        try (OutputStream output = resolver.openOutputStream(uri, "w")) {
            if (output == null) throw new IOException("Couldn't save " + source.getName());
            Files.copy(source.toPath(), output);
        } catch (IOException failure) {
            try {
                DocumentsContract.deleteDocument(resolver, uri);
            } catch (IOException | RuntimeException cleanupFailure) {
                failure.addSuppressed(cleanupFailure);
            }
            throw failure;
        }
    }
}
