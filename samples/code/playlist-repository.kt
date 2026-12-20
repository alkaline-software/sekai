/*
 * playlist-repository.kt
 *
 * The playlist layer of a fictional music app, Tidepool: coroutines and
 * flows, sealed results, variance on generics, extension functions,
 * delegation and a small DSL.
 *
 * /* Kotlin block comments nest, so this inner comment is fine. */
 */
@file:JvmName("PlaylistRepository")
@file:Suppress("unused", "MemberVisibilityCanBePrivate")

package app.tidepool.playlists

import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.withContext
import kotlin.properties.Delegates
import kotlin.time.Duration
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.seconds

// ---- model -----------------------------------------------------------------

@JvmInline
value class TrackId(val raw: String) {
    init { require(raw.matches(Regex("""^trk_[A-Za-z0-9]{10}$"""))) { "bad track id: $raw" } }
}

data class Track(
    val id: TrackId,
    val title: String,
    val artist: String,
    val length: Duration,
    val explicit: Boolean = false,
)

data class Playlist(
    val id: Long,
    val name: String,
    val tracks: List<Track> = emptyList(),
    val collaborators: Set<String> = emptySet(),
) {
    val totalLength: Duration get() = tracks.fold(Duration.ZERO) { acc, t -> acc + t.length }
}

sealed interface Outcome<out T> {
    data class Ok<out T>(val value: T) : Outcome<T>
    data class Failed(val error: Throwable, val retryable: Boolean) : Outcome<Nothing>
    data object Loading : Outcome<Nothing>
}

inline fun <T, R> Outcome<T>.map(transform: (T) -> R): Outcome<R> = when (this) {
    is Outcome.Ok -> Outcome.Ok(transform(value))
    is Outcome.Failed -> this
    Outcome.Loading -> Outcome.Loading
}

// ---- variance --------------------------------------------------------------

/** A source only produces T: covariant. */
interface Source<out T> { suspend fun next(): T? }

/** A sink only consumes T: contravariant. */
fun interface Sink<in T> { fun accept(item: T) }

fun <T> copyAll(from: List<out T>, into: Sink<in T>): Int {
    from.forEach(into::accept)
    return from.size
}

fun <T : Comparable<T>> List<T>.isSortedAscending(): Boolean = zipWithNext().all { (a, b) -> a <= b }

// ---- the repository --------------------------------------------------------

interface PlaylistDao {
    suspend fun load(id: Long): Playlist?
    suspend fun save(playlist: Playlist)
    suspend fun tracksFor(ids: List<TrackId>): List<Track>
}

/**
 * Keeps playlists in memory as [Outcome]s behind a [StateFlow], so every screen that shows a playlist (the library grid, the now-playing sheet, the car mode list, the home screen widget) observes one source and redraws when a refresh, an edit from another device, or a failed load changes what it should show.
 */
class PlaylistRepository(
    private val dao: PlaylistDao,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : AutoCloseable {

    private val state = MutableStateFlow<Map<Long, Outcome<Playlist>>>(emptyMap())
    val playlists: StateFlow<Map<Long, Outcome<Playlist>>> = state.asStateFlow()

    var saves: Int by Delegates.observable(0) { _, old, new -> if (new - old > 1) println("⚠️ skipped a count") }
        private set

    val lastSaved: String by lazy(LazyThreadSafetyMode.PUBLICATION) { "never" }

    fun observe(id: Long): Flow<Outcome<Playlist>> =
        playlists.map { it[id] ?: Outcome.Loading }.distinctUntilChanged()

    suspend fun refresh(vararg ids: Long): List<Outcome<Playlist>> = coroutineScope {
        ids.map { id ->
            async(io) {
                val result = runCatching { dao.load(id) ?: error("playlist $id is gone") }
                    .fold(
                        onSuccess = { Outcome.Ok(it) },
                        onFailure = { Outcome.Failed(it, retryable = it !is IllegalStateException) },
                    )
                state.value = state.value + (id to result)
                result
            }
        }.awaitAll()
    }

    suspend fun addTracks(playlistId: Long, trackIds: List<TrackId>): Outcome<Playlist> = withContext(io) {
        val current = dao.load(playlistId) ?: return@withContext Outcome.Failed(NoSuchElementException("#$playlistId"), false)
        val incoming = dao.tracksFor(trackIds).filterNot { t -> current.tracks.any { it.id == t.id } }
        val updated = current.copy(tracks = current.tracks + incoming)
        dao.save(updated)
        saves++
        Outcome.Ok(updated)
    }

    fun describe(outcome: Outcome<Playlist>): String = when (outcome) {
        is Outcome.Ok -> with(outcome.value) {
            when {
                tracks.isEmpty() -> "“$name” is empty"
                totalLength > 3_600.seconds -> "“$name”: ${tracks.size} tracks, over an hour (${totalLength.inWholeMinutes} min)"
                else -> "“$name”: ${tracks.size} tracks, ${totalLength.inWholeMinutes} min"
            }
        }
        is Outcome.Failed -> if (outcome.retryable) "Couldn't load, retrying: ${outcome.error.message}" else "Gone: ${outcome.error.message ?: "unknown"}"
        Outcome.Loading -> "Loading…"
    }

    override fun close() { state.value = emptyMap() }

    companion object {
        const val SELECT_WITH_TRACKS = """
            SELECT p.id, p.name, t.id AS track_id, t.title, t.artist, t.length_ms
            FROM playlists p
            LEFT JOIN playlist_tracks pt ON pt.playlist_id = p.id
            LEFT JOIN tracks t ON t.id = pt.track_id
            WHERE p.id = :id AND (t.explicit = 0 OR :allowExplicit = 1)
            ORDER BY pt.position
        """

        fun searchSql(term: String, limit: Int = 50): String =
            "SELECT id, title, artist FROM tracks WHERE title LIKE '%${term.replace("'", "''")}%' ESCAPE '\\' ORDER BY play_count DESC LIMIT $limit"
    }
}

// ---- a tiny DSL ------------------------------------------------------------

@DslMarker annotation class PlaylistDsl

@PlaylistDsl
class PlaylistBuilder(private val name: String) {
    private val tracks = mutableListOf<Track>()
    private var n = 0

    operator fun String.unaryPlus() {
        val (title, artist) = split(" / ", limit = 2).let { it[0] to it.getOrElse(1) { "Unknown" } }
        tracks += Track(TrackId("trk_" + (++n).toString().padStart(10, '0')), title, artist, (180_000 + n * 7_000).milliseconds)
    }

    fun build() = Playlist(id = name.hashCode().toLong(), name = name, tracks = tracks.toList())
}

fun playlist(name: String, block: PlaylistBuilder.() -> Unit): Playlist = PlaylistBuilder(name).apply(block).build()

val sundayMorning = playlist("Sunday Morning ☕") {
    +"Gymnopédie No. 1 / Erik Satie"
    +"月の光 / Claude Debussy"
    +"봄날 / Seoul Strings"
    +"لونغا نهاوند / Cairo Ensemble"
    +"Ma fleur, mon cœur"
}

val escapes = "tab\t newline\n quote\" dollar\$ unicode\u00E9 backslash\\ char:${'\''}"
val rawDollar = """price: ${'$'}9.99 and a template ${sundayMorning.name.uppercase()}"""
