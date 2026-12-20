import java.util.Properties
import org.gradle.api.GradleException

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
}

val keystorePropertiesFile = rootProject.file("keystore.properties")
val keystoreProperties = Properties()
val hasKeystoreProperties = keystorePropertiesFile.isFile
if (hasKeystoreProperties) {
    keystorePropertiesFile.inputStream().use { keystoreProperties.load(it) }
}

val releaseBuildTaskNames = setOf(
    "assembleRelease",
    "bundleRelease",
    "packageRelease",
    "packageReleaseBundle",
    "signReleaseBundle",
    "validateSigningRelease",
)
val appTaskPrefix = if (path == ":") ":" else "$path:"

gradle.taskGraph.whenReady {
    val runningReleaseTask = allTasks.any { task ->
        task.path == "$appTaskPrefix${task.name}" && task.name in releaseBuildTaskNames
    }
    if (runningReleaseTask) {
        if (!hasKeystoreProperties) {
            throw GradleException(
                "Release signing requires ${keystorePropertiesFile.absolutePath}. " +
                    "Copy android/keystore.properties.example to android/keystore.properties and run " +
                    "android/build_release.ps1 (or keytool) to generate the release keystore."
            )
        }

        val requiredKeys = listOf("storeFile", "storePassword", "keyAlias", "keyPassword")
        val missingKeys = requiredKeys.filter { keystoreProperties.getProperty(it).isNullOrBlank() }
        if (missingKeys.isNotEmpty()) {
            throw GradleException(
                "Invalid android/keystore.properties: missing ${missingKeys.joinToString(", ")}."
            )
        }

        val storePass = keystoreProperties.getProperty("storePassword")
        val keyPass = keystoreProperties.getProperty("keyPassword")
        if (storePass == "CHANGE_ME" || keyPass == "CHANGE_ME") {
            throw GradleException(
                "Update storePassword and keyPassword in android/keystore.properties before building a release."
            )
        }

        val resolvedStoreFile = rootProject.file(keystoreProperties.getProperty("storeFile").trim())
        if (!resolvedStoreFile.isFile) {
            throw GradleException(
                "Release keystore not found at ${resolvedStoreFile.absolutePath}. " +
                    "Run android/build_release.ps1 or keytool to create it."
            )
        }
    }
}

android {
    namespace = "com.magix.assistant"
    compileSdk = 36

    defaultConfig {
        applicationId = "com.magix.assistant"
        minSdk = 29
        targetSdk = 36
        versionCode = 1
        versionName = "1.0.0"

        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    signingConfigs {
        if (hasKeystoreProperties) {
            create("release") {
                val storeFileProp = keystoreProperties.getProperty("storeFile")?.trim().orEmpty()
                if (storeFileProp.isNotEmpty()) {
                    storeFile = rootProject.file(storeFileProp)
                }
                storePassword = keystoreProperties.getProperty("storePassword")
                keyAlias = keystoreProperties.getProperty("keyAlias")?.trim()
                keyPassword = keystoreProperties.getProperty("keyPassword")
            }
        }
    }

    buildTypes {
        release {
            isDebuggable = false
            isMinifyEnabled = true
            isShrinkResources = true
            if (hasKeystoreProperties) {
                signingConfig = signingConfigs.getByName("release")
            }
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }
        debug {
            isMinifyEnabled = false
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }

    buildFeatures {
        compose = true
    }

    packaging {
        resources {
            excludes += "/META-INF/{AL2.0,LGPL2.1}"
        }
    }

    testOptions {
        unitTests.isReturnDefaultValues = true
    }
}

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.lifecycle.runtime.ktx)
    implementation(libs.androidx.activity.compose)

    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.ui.graphics)
    implementation(libs.androidx.compose.ui.tooling.preview)
    implementation(libs.androidx.compose.material3)
    implementation(libs.androidx.compose.material.icons.core)

    implementation(libs.okhttp)
    implementation(libs.kotlinx.coroutines.android)

    testImplementation(libs.junit)
    debugImplementation(libs.androidx.compose.ui.tooling)
}
