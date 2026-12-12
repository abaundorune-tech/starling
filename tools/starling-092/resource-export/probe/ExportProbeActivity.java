package io.github.juanluci.starling;

import android.app.Activity;
import android.content.ContentResolver;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;
import android.os.ParcelFileDescriptor;
import android.provider.DocumentsContract;
import android.util.Log;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.util.HashSet;
import java.util.Set;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

/** Android CI-only probe. All files and names below are synthetic. */
public final class ExportProbeActivity extends Activity {
    private static void require(boolean value, String message) {
        if (!value) throw new AssertionError(message);
    }
    private static void write(File file, byte[] data) throws Exception {
        require(file.getParentFile().isDirectory() || file.getParentFile().mkdirs(), "mkdirs");
        try (FileOutputStream out = new FileOutputStream(file)) { out.write(data); }
    }
    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        new Thread(() -> {
            try {
                File files = getFilesDir();
                write(new File(files, "resources/sunrise-resources.json"), "{\"data_version\":5023}".getBytes("UTF-8"));
                write(new File(files, "resources/assets/example"), new byte[] {1, 2, 3});
                write(new File(files, "accounts/secret"), "synthetic-secret".getBytes("UTF-8"));
                String authority = getPackageName() + ".documents";
                ContentResolver resolver = getContentResolver();
                Uri children = DocumentsContract.buildChildDocumentsUri(authority, "starling");
                boolean found = false;
                try (Cursor c = resolver.query(children, null, null, null, null)) {
                    require(c != null, "children query");
                    int id = c.getColumnIndexOrThrow(DocumentsContract.Document.COLUMN_DOCUMENT_ID);
                    while (c.moveToNext()) if ("prepared-resources-export".equals(c.getString(id))) found = true;
                }
                require(found, "resource export must appear in root");
                Uri document = DocumentsContract.buildDocumentUri(authority, "prepared-resources-export");
                try (Cursor c = resolver.query(document, null, null, null, null)) {
                    require(c != null && c.moveToFirst(), "document query");
                    int name = c.getColumnIndexOrThrow(DocumentsContract.Document.COLUMN_DISPLAY_NAME);
                    require("prepared-resources.zip".equals(c.getString(name)), "zip name");
                    int flags = c.getColumnIndexOrThrow(DocumentsContract.Document.COLUMN_FLAGS);
                    require(c.getInt(flags) == 0, "read-only flags");
                }
                byte[] data;
                try (ParcelFileDescriptor fd = resolver.openFileDescriptor(document, "r")) {
                    require(fd != null, "readable descriptor");
                    try (InputStream in = new ParcelFileDescriptor.AutoCloseInputStream(fd);
                         ByteArrayOutputStream out = new ByteArrayOutputStream()) {
                        byte[] buf = new byte[1024];
                        int n;
                        while ((n = in.read(buf)) != -1) out.write(buf, 0, n);
                        fd.checkError();
                        data = out.toByteArray();
                    }
                }
                Set<String> entries = new HashSet<>();
                try (ZipInputStream zip = new ZipInputStream(new ByteArrayInputStream(data))) {
                    ZipEntry entry; byte[] buf = new byte[1024];
                    while ((entry = zip.getNextEntry()) != null) {
                        entries.add(entry.getName());
                        while (zip.read(buf) != -1) { }
                    }
                }
                require(entries.size() == 2 && entries.contains("assets/example") && entries.contains("sunrise-resources.json"), "only resources exported");
                boolean denied = false;
                try (ParcelFileDescriptor ignored = resolver.openFileDescriptor(document, "rw")) { }
                catch (Exception expected) { denied = true; }
                require(denied, "write mode must be refused");
                Log.i("ResourceExportProbe", "PASS private resources, zip and read-only provider");
            } catch (Throwable error) {
                Log.e("ResourceExportProbe", "FAIL synthetic provider check", error);
            }
        }, "export-probe").start();
    }
}
