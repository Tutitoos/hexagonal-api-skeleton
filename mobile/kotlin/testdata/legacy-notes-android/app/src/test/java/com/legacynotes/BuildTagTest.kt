package com.legacynotes

import org.junit.Assert.assertEquals
import org.junit.Test

class BuildTagTest {
    @Test
    fun buildTagIsVersioned() {
        assertEquals("v7", BUILD_TAG)
    }
}
