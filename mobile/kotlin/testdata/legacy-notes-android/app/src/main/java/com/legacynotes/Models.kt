package com.legacynotes

import java.io.Serializable

// Serializable on purpose: the notes file is written and read with Java serialization.
data class Note(
    val id: String,
    var title: String,
    var body: String,
    var updatedAt: Long,
    var dirty: Boolean = false,
) : Serializable
