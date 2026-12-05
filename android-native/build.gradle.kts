// Versi dipin ke kombinasi yang sudah stabil dan cocok dengan compileSdk 35.
// Compose BOM 2026.x menuntut compileSdk 36, jadi sengaja tidak dipakai di A1.
plugins {
    id("com.android.application") version "8.7.3" apply false
    id("org.jetbrains.kotlin.android") version "2.0.21" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.0.21" apply false
}
