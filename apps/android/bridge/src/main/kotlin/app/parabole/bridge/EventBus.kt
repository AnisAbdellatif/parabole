package app.parabole.bridge

import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.asSharedFlow
import uniffi.parabole_ffi.CoreEvent
import uniffi.parabole_ffi.EventListener

/** Core events arrive on a Rust thread; [post] hops them to the thread the app wants (main on Android). */
class EventBus(private val post: (Runnable) -> Unit = { it.run() }) : EventListener {
    private val shared = MutableSharedFlow<CoreEvent>(replay = 0, extraBufferCapacity = 64)
    val events: SharedFlow<CoreEvent> = shared.asSharedFlow()

    override fun onEvent(event: CoreEvent) {
        post(Runnable { shared.tryEmit(event) })
    }
}
