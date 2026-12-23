package com.wdvx.player;

import static android.provider.DocumentsContract.Document.*;

import android.content.ContentResolver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.database.Cursor;
import android.net.Uri;
import android.provider.DocumentsContract;
import android.webkit.MimeTypeMap;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.attribute.FileTime;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashSet;
import java.util.Locale;
import java.util.Set;
import java.util.UUID;
import java.util.stream.Stream;
import java.nio.file.Paths;

final class Documents {
    static final int MULTIPLE_FILES = 1;
    static final int MUSIC_FOLDER = 2;
    static final int OUTPUT_FOLDER = 3;
    static final int SAVE_FILE = 4;
    private static final String[] COLUMNS = {
        COLUMN_DOCUMENT_ID, COLUMN_DISPLAY_NAME, COLUMN_MIME_TYPE, COLUMN_SIZE, COLUMN_LAST_MODIFIED
    };

    private final ContentResolver resolver;
    private final Path music;
    private final Path cache;
    private final SharedPreferences folders;

    Documents(Context context) {
        resolver = context.getContentResolver();
        music = context.getFilesDir().toPath().resolve("wdvx-rust/music");
        cache = context.getCacheDir().toPath().resolve("documents");
        folders = context.getSharedPreferences("music-folders", Context.MODE_PRIVATE);
    }

    String[] handleSelection(int kind, String filter, String source, Intent selection) throws IOException {
        Uri uri = selection.getData();
        if (kind == SAVE_FILE) {
            write(uri, new File(source));
            return new String[] {source};
        }
        if (kind == OUTPUT_FOLDER) {
            persist(uri, selection, Intent.FLAG_GRANT_WRITE_URI_PERMISSION);
            return new String[] {uri.toString()};
        }
        if (kind == MUSIC_FOLDER) {
            persist(uri, selection, Intent.FLAG_GRANT_READ_URI_PERMISSION);
            Uri document = DocumentsContract.buildDocumentUriUsingTree(uri, DocumentsContract.getTreeDocumentId(uri));
            Path output = music.resolve("folders").resolve(key(uri)).resolve(name(document));
            Set<String> extensions = new HashSet<>(Arrays.asList(filter.split(",")));
            extensions.add("lrc");
            extensions.add("txt");
            syncTree(uri, output, extensions);
            output = output.toRealPath();
            if (!folders.edit().putString(output.toString(), uri.toString())
                    .putString("extensions", String.join(",", extensions)).commit()) {
                throw new IOException("Couldn't register the Android music folder");
            }
            return new String[] {output.toString()};
        }
        Set<String> extensions = filter.isEmpty() ? Collections.emptySet()
                : new HashSet<>(Arrays.asList(filter.split(",")));
        var paths = new ArrayList<String>();
        var items = selection.getClipData();
        if (items == null) {
            paths.add(importFile(uri, extensions));
        } else {
            for (int index = 0; index < items.getItemCount(); index++) {
                paths.add(importFile(items.getItemAt(index).getUri(), extensions));
            }
        }
        return paths.toArray(new String[0]);
    }

    private void persist(Uri uri, Intent selection, int mode) throws IOException {
        if (uri == null || (selection.getFlags() & mode) == 0) {
            throw new IOException("Android did not grant access to this folder");
        }
        resolver.takePersistableUriPermission(uri, mode);
    }

    private String importFile(Uri uri, Set<String> extensions) throws IOException {
        String name = name(uri);
        String extension = extension(name);
        if (!extensions.isEmpty() && !extensions.contains(extension)) {
            throw new IOException("Unsupported file: " + name);
        }
        Path root = Arrays.asList("aac", "aiff", "flac", "m4a", "mp3", "ogg", "opus", "wav", "webm", "wma")
                .contains(extension) ? music.resolve("files") : cache;
        Path output = root.resolve(key(uri)).resolve(name);
        copy(uri, output, -1, 0);
        return output.toString();
    }

    void refresh(String folder) throws IOException {
        String uri = folders.getString(folder, null);
        if (uri != null) {
            syncTree(Uri.parse(uri), Paths.get(folder),
                    new HashSet<>(Arrays.asList(folders.getString("extensions", "").split(","))));
        }
    }

    private void syncTree(Uri uri, Path output, Set<String> extensions) throws IOException {
        var files = new HashSet<Path>();
        copyTree(uri, DocumentsContract.getTreeDocumentId(uri), output, extensions, files, 0);
        try (Stream<Path> entries = Files.walk(output)) {
            for (Path old : (Iterable<Path>) entries.filter(Files::isRegularFile)::iterator) {
                if (!files.contains(old)) Files.delete(old);
            }
        }
    }

    private void copyTree(Uri root, String id, Path directory, Set<String> extensions,
            Set<Path> files, int depth) throws IOException {
        if (depth > 64) throw new IOException("The selected folder is nested too deeply");
        Files.createDirectories(directory);
        Uri children = DocumentsContract.buildChildDocumentsUriUsingTree(root, id);
        try (Cursor entries = resolver.query(children, COLUMNS, null, null, null)) {
            if (entries == null) throw new IOException("Couldn't read the Android music folder");
            while (entries.moveToNext()) {
                String child = entries.getString(0);
                String filename = safeName(entries.getString(1));
                Path path = directory.resolve(filename);
                if (MIME_TYPE_DIR.equals(entries.getString(2))) {
                    copyTree(root, child, path, extensions, files, depth + 1);
                } else if (extensions.contains(extension(filename))) {
                    if (!files.add(path)) throw new IOException("Duplicate name in music folder: " + filename);
                    Uri document = DocumentsContract.buildDocumentUriUsingTree(root, child);
                    long size = entries.isNull(3) ? -1 : entries.getLong(3);
                    long changed = entries.isNull(4) ? 0 : entries.getLong(4);
                    copy(document, path, size, changed);
                }
            }
        }
    }

    private void copy(Uri uri, Path target, long size, long changed) throws IOException {
        if (changed > 0 && size >= 0 && Files.isRegularFile(target)
                && Files.size(target) == size && Files.getLastModifiedTime(target).toMillis() == changed) {
            return;
        }
        Files.createDirectories(target.getParent());
        Path temporary = Files.createTempFile(target.getParent(), ".import-", ".tmp");
        try {
            try (InputStream input = resolver.openInputStream(uri)) {
                if (input == null) throw new IOException("Couldn't open " + target.getFileName());
                Files.copy(input, temporary, StandardCopyOption.REPLACE_EXISTING);
            }
            if (changed > 0) Files.setLastModifiedTime(temporary, FileTime.fromMillis(changed));
            Files.move(temporary, target, StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
        } finally {
            Files.deleteIfExists(temporary);
        }
    }

    void exportToFolder(Uri folder, File source) throws IOException {
        Uri parent = DocumentsContract.buildDocumentUriUsingTree(folder, DocumentsContract.getTreeDocumentId(folder));
        String type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(extension(source.getName()));
        Uri target = DocumentsContract.createDocument(resolver, parent,
                type == null ? "application/octet-stream" : type, source.getName());
        write(target, source);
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

    private String name(Uri uri) throws IOException {
        if (uri == null || !"content".equals(uri.getScheme())) throw new IOException("Choose a local document");
        try (Cursor item = resolver.query(uri, new String[] {COLUMN_DISPLAY_NAME}, null, null, null)) {
            if (item == null || !item.moveToFirst()) throw new IOException("No filename for the selected document");
            return safeName(item.getString(0));
        }
    }

    private static String safeName(String name) throws IOException {
        if (name == null || name.trim().isEmpty() || name.equals(".") || name.equals("..")
                || name.contains("/") || name.contains("\\") || name.indexOf('\0') >= 0) {
            throw new IOException("Invalid document name");
        }
        return name;
    }

    private static String extension(String name) {
        int dot = name.lastIndexOf('.');
        return dot < 0 ? "" : name.substring(dot + 1).toLowerCase(Locale.ROOT);
    }

    private static String key(Uri uri) {
        return UUID.nameUUIDFromBytes(uri.toString().getBytes(StandardCharsets.UTF_8)).toString();
    }
}
