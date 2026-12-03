package com.convx.music.client.desktop

import com.convx.music.account.SecureSessionStore
import com.convx.music.playback.PlaybackSnapshot
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.getAndUpdate
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.swing.Swing
import kotlinx.coroutines.withContext
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json

internal data class DesktopLastFmState(
    val username: String? = null,
    val awaitingApproval: Boolean = false,
    val expired: Boolean = false,
    val busy: Boolean = true,
    val message: String? = null,
)

internal class DesktopLastFm(
    playback: StateFlow<PlaybackSnapshot>,
    private val store: SecureSessionStore,
    private val api: DesktopLastFmApi = DesktopLastFmApi(),
) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val mutableState = MutableStateFlow(DesktopLastFmState())
    val state = mutableState.asStateFlow()
    private val connection = MutableStateFlow<LastFmConnection?>(null)
    private var pending: PendingApproval? = null

    init {
        scope.launch {
            perform("Could not read the saved Last.fm session. Check your system credential store.") {
                store.read()?.let { activate(Json.decodeFromString<LastFmConnection>(it)) }
            }
        }
        scope.launch {
            connection.collectLatest { account ->
                if (account != null) sharePlayback(account, playback)
            }
        }
    }

    fun begin(apiKey: String, secret: String, openBrowser: (String) -> Unit) {
        startAction("Could not start Last.fm authorization. Check your network and browser.") {
            val credentials = LastFmCredentials(apiKey.trim(), secret.trim())
            if (credentials.apiKey.isBlank() || credentials.secret.isBlank()) return@startAction
            val approval = PendingApproval(credentials, api.requestToken(credentials))
            pending = approval
            mutableState.update { it.copy(awaitingApproval = true) }
            openApproval(approval, openBrowser)
        }
    }

    fun reopenApproval(openBrowser: (String) -> Unit) {
        startAction("Could not open the Last.fm authorization page.") {
            pending?.let { openApproval(it, openBrowser) }
        }
    }

    fun finish() {
        startAction("Could not finish connecting to Last.fm. Check your network and system credential store.") {
            val approval = pending ?: return@startAction
            val account = api.connect(approval.credentials, approval.token)
            clearApproval()
            store.write(Json.encodeToString(account))
            activate(account)
        }
    }

    fun cancelApproval() = startAction("Could not cancel Last.fm authorization.") { clearApproval() }

    fun disconnect() {
        startAction("Could not remove the saved Last.fm session. Check your system credential store and try again.") {
            val previous = connection.getAndUpdate { null }
            try {
                store.clear()
            } catch (failure: Exception) {
                connection.value = previous
                throw failure
            }
            mutableState.update { it.copy(username = null, expired = false) }
        }
    }

    fun close() {
        scope.cancel()
        api.close()
    }

    private fun activate(account: LastFmConnection) {
        mutableState.update { it.copy(username = account.username, expired = false) }
        connection.value = account
    }

    private fun clearApproval() {
        pending = null
        mutableState.update { it.copy(awaitingApproval = false) }
    }

    private suspend fun openApproval(approval: PendingApproval, openBrowser: (String) -> Unit) =
        withContext(Dispatchers.Swing) { openBrowser(api.authorizationUrl(approval.credentials, approval.token)) }

    private fun startAction(failureMessage: String, operation: suspend () -> Unit) {
        val before = mutableState.value
        if (before.busy || !mutableState.compareAndSet(before, before.copy(busy = true, message = null))) return
        scope.launch { perform(failureMessage, operation) }
    }

    private suspend fun perform(failureMessage: String, operation: suspend () -> Unit) {
        try {
            operation()
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (failure: LastFmApiException) {
            if (failure.code == 15) clearApproval()
            mutableState.update { it.copy(message = failure.message) }
        } catch (_: Exception) {
            mutableState.update { it.copy(message = failureMessage) }
        } finally {
            mutableState.update { it.copy(busy = false) }
        }
    }

    private suspend fun sharePlayback(account: LastFmConnection, playback: StateFlow<PlaybackSnapshot>): Unit = coroutineScope {
        val listening = LastFmListening()
        var nowPlayingRequest: Job? = null
        playback.collect { snapshot ->
            val updates = listening.update(snapshot, System.nanoTime() / 1_000_000L, System.currentTimeMillis() / 1_000L)
            for (update in updates) {
                if (update.scrobble) launch { send(account, update) }
                else {
                    nowPlayingRequest?.cancel()
                    nowPlayingRequest = launch { send(account, update) }
                }
            }
        }
    }

    private suspend fun send(account: LastFmConnection, update: LastFmPlaybackUpdate) {
        if (connection.value !== account) return
        try {
            api.send(account, update)
            if (connection.value === account) mutableState.update { if (it.busy) it else it.copy(message = null) }
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (failure: LastFmApiException) {
            if (failure.code == 9 && connection.compareAndSet(account, null)) {
                mutableState.update { it.copy(expired = true, message = failure.message) }
            } else if (connection.value === account) {
                mutableState.update { it.copy(message = failure.message) }
            }
        } catch (_: Exception) {
            if (connection.value === account) {
                mutableState.update { it.copy(message = "Could not share this track with Last.fm.") }
            }
        }
    }

    private class PendingApproval(val credentials: LastFmCredentials, val token: String)
}
