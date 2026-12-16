package dev.openlintel.todos.infrastructure.storage

import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.nio.file.Files
import java.nio.file.StandardCopyOption

/** Replaces [target] in one step: the bytes land in a sibling temp file, are flushed to disk, then renamed over it. */
internal object AtomicFile {
    @Throws(IOException::class)
    fun write(
        target: File,
        bytes: ByteArray,
    ) {
        val directory = checkNotNull(target.absoluteFile.parentFile)
        directory.mkdirs()
        val temporary = File(directory, "${target.name}.tmp")
        try {
            FileOutputStream(temporary).use { output ->
                output.write(bytes)
                output.fd.sync()
            }
            Files.move(
                temporary.toPath(),
                target.toPath(),
                StandardCopyOption.ATOMIC_MOVE,
                StandardCopyOption.REPLACE_EXISTING,
            )
        } finally {
            temporary.delete()
        }
    }
}
