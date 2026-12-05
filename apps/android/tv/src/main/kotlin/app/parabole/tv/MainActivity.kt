package app.parabole.tv

import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import app.parabole.tv.ui.nav.AppNav
import app.parabole.tv.ui.theme.ParaboleTheme
import kotlinx.coroutines.runBlocking

class MainActivity : ComponentActivity() {
    private val container get() = (application as ParaboleApp).container

    private val localNetwork = registerForActivityResult(ActivityResultContracts.RequestPermission()) { }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        requestLocalNetworkAccess()
        setContent { ParaboleTheme { AppNav(container) } }
    }

    // Plain string: the constant only exists in the newest SDKs, the permission is only enforced there.
    private fun requestLocalNetworkAccess() {
        val permission = "android.permission.ACCESS_LOCAL_NETWORK"
        if (Build.VERSION.SDK_INT >= 37 && checkSelfPermission(permission) != PackageManager.PERMISSION_GRANTED) {
            localNetwork.launch(permission)
        }
    }

    override fun onStart() {
        super.onStart()
        container.onForeground()
    }

    override fun onStop() {
        container.onBackground()
        super.onStop()
    }

    override fun onDestroy() {
        if (isFinishing) runBlocking { container.shutdown() }
        super.onDestroy()
    }
}
