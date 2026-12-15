package io.github.juanluci.starling;

import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.FileVisitResult;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.SimpleFileVisitor;
import java.nio.file.attribute.BasicFileAttributes;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;

/** Only the app-private prepared resources directory, never its parent or profiles. */
final class PreparedResourcesZip {
    private static final String MANIFEST = "sunrise-resources.json";
    private PreparedResourcesZip() {}

    static boolean available(File privateFiles) {
        Path root = privateFiles.toPath().resolve("resources");
        Path manifest = root.resolve(MANIFEST);
        return Files.isDirectory(root, LinkOption.NOFOLLOW_LINKS)
                && Files.isRegularFile(manifest, LinkOption.NOFOLLOW_LINKS);
    }

    /** Writes a complete zip or throws; caller must signal an error on a partial stream. */
    static void write(File privateFiles, OutputStream output) throws IOException {
        if (!available(privateFiles)) throw new IOException("No prepared resources available");
        Path root = privateFiles.toPath().resolve("resources");
        Path manifest = root.resolve(MANIFEST);
        class Zip extends ZipOutputStream {
            Zip(OutputStream out) { super(out); }
            void release() { def.end(); }
        }
        Zip zip = new Zip(output);
        try {
            Files.walkFileTree(root, new SimpleFileVisitor<Path>() {
                @Override public FileVisitResult preVisitDirectory(Path path, BasicFileAttributes attrs) throws IOException {
                    if (attrs.isSymbolicLink() || !attrs.isDirectory()) throw new IOException("Unsafe resource directory");
                    return FileVisitResult.CONTINUE;
                }
                @Override public FileVisitResult visitFile(Path path, BasicFileAttributes attrs) throws IOException {
                    if (attrs.isSymbolicLink() || !attrs.isRegularFile()) throw new IOException("Unsafe resource entry");
                    if (!path.equals(manifest)) add(root, path, zip);
                    return FileVisitResult.CONTINUE;
                }
            });
            // The importer recognizes this manifest. Never write it to an archive
            // unless traversal of the remaining files completed successfully.
            add(root, manifest, zip);
            zip.finish();
            zip.flush();
        } finally {
            zip.release(); // does not close the pipe or complete a failed archive
        }
    }

    private static void add(Path root, Path file, ZipOutputStream zip) throws IOException {
        if (!Files.isRegularFile(file, LinkOption.NOFOLLOW_LINKS)) throw new IOException("Resource changed during export");
        String name = root.relativize(file).toString().replace(File.separatorChar, '/');
        zip.putNextEntry(new ZipEntry(name));
        try (InputStream input = Files.newInputStream(file)) {
            byte[] buffer = new byte[32768];
            int n;
            while ((n = input.read(buffer)) != -1) zip.write(buffer, 0, n);
        }
        zip.closeEntry();
    }
}
