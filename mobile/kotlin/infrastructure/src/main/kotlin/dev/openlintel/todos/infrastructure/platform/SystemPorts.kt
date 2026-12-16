package dev.openlintel.todos.infrastructure.platform

import dev.openlintel.todos.core.ports.Clock
import dev.openlintel.todos.core.ports.IdGenerator
import java.time.Instant
import java.util.UUID

/** shortcut: the device clock stamps creation and completion with no skew correction, so a wrong clock orders todos wrongly; take server-assigned times once the server orders todos. */
class SystemClock : Clock {
    override fun now(): Instant = Instant.now()
}

class RandomUuidGenerator : IdGenerator {
    override fun next(): UUID = UUID.randomUUID()
}
