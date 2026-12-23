package org.mithu.lite
import android.annotation.SuppressLint
import android.app.*
import android.content.*
import android.content.pm.PackageManager
import android.graphics.*
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.*
import android.provider.MediaStore
import android.view.*
import android.view.inputmethod.EditorInfo
import android.webkit.*
import android.widget.*
import androidx.activity.OnBackPressedCallback
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import androidx.webkit.*
import org.json.*
import java.io.File
/**
 * Mithu mobile browser shell, v0.5 UI: top Home/address/Menu bar and
 * a 56dp bottom bar (Back, Forward, New tab, tab count, Menu), menu
 * sheet, tab grid and management screens in the v0.5 palette, wired to
 * the real WebViews and stored history/bookmarks/downloads.
 */
class MainActivity : AppCompatActivity() {
 private class Tab(val web:WebView,var title:String,val incognito:Boolean,var desktop:Boolean=false){
  var thumb:Bitmap?=null; var favicon:Bitmap?=null }
 private lateinit var address:EditText; private lateinit var tabsBtn:TextView
 private lateinit var backBtn:ImageButton; private lateinit var fwdBtn:ImageButton; private lateinit var tabSlot:FrameLayout
 private lateinit var progress:ProgressBar; private lateinit var pages:FrameLayout
 private lateinit var assets:WebViewAssetLoader; private lateinit var root:LinearLayout
 private lateinit var findBar:LinearLayout; private lateinit var findInput:EditText; private lateinit var findCount:TextView
 private val tabs=mutableListOf<Tab>(); private var current=-1
 private val prefs by lazy{getSharedPreferences("mithu",MODE_PRIVATE)}
 private var dark=false; private var zoom=100; private var desktopDefault=false
 private var fileCallback:ValueCallback<Array<Uri>>?=null
 private val filePicker=registerForActivityResult(ActivityResultContracts.StartActivityForResult()){r->
   val uris=if(r.resultCode==RESULT_OK){val d=r.data; when{ d?.clipData!=null->Array(d.clipData!!.itemCount){d.clipData!!.getItemAt(it).uri}; d?.data!=null->arrayOf(d.data!!); else->null}}else null
   fileCallback?.onReceiveValue(uris); fileCallback=null }
 private fun dp(v:Int)=(v*resources.displayMetrics.density).toInt()
 private fun bg()=if(dark)Color.rgb(41,42,45)else Color.WHITE
 private fun fg()=if(dark)Color.rgb(232,234,237)else Color.rgb(32,33,36)
 private fun muted()=if(dark)Color.rgb(189,193,198)else Color.rgb(83,91,102)
 private fun card()=if(dark)Color.rgb(54,57,64)else Color.rgb(246,248,251)
 private fun accent()=if(dark)Color.rgb(168,199,250)else Color.rgb(11,87,208)
 private fun pill()=if(dark)Color.rgb(57,59,64)else Color.rgb(239,243,250)
 @SuppressLint("SetJavaScriptEnabled")
 override fun onCreate(s:Bundle?){super.onCreate(s)
  dark=prefs.getBoolean("dark",false); zoom=prefs.getInt("zoom",100); desktopDefault=prefs.getBoolean("desktop",false)
  assets=WebViewAssetLoader.Builder().addPathHandler("/assets/",WebViewAssetLoader.AssetsPathHandler(this)).build()
  root=LinearLayout(this).apply{orientation=LinearLayout.VERTICAL;setBackgroundColor(bg())}
  root.setOnApplyWindowInsetsListener{v,i->
   if(Build.VERSION.SDK_INT>=30){val b=i.getInsets(WindowInsets.Type.statusBars() or WindowInsets.Type.navigationBars() or WindowInsets.Type.displayCutout());v.setPadding(b.left,b.top,b.right,b.bottom)}
   else @Suppress("DEPRECATION") v.setPadding(i.systemWindowInsetLeft,i.systemWindowInsetTop,i.systemWindowInsetRight,i.systemWindowInsetBottom); i}
  root.addView(toolbar(),LinearLayout.LayoutParams(-1,dp(56)))
  progress=ProgressBar(this,null,android.R.attr.progressBarStyleHorizontal).apply{max=100;visibility=View.GONE}
  root.addView(progress,LinearLayout.LayoutParams(-1,dp(3)))
  findBar=buildFindBar(); root.addView(findBar,LinearLayout.LayoutParams(-1,dp(52)))
  pages=FrameLayout(this); root.addView(pages,LinearLayout.LayoutParams(-1,0,1f))
  root.addView(bottomBar(),LinearLayout.LayoutParams(-1,dp(56)))
  setContentView(root)
  onBackPressedDispatcher.addCallback(this,object:OnBackPressedCallback(true){override fun handleOnBackPressed(){
   if(findBar.visibility==View.VISIBLE){hideFind();return}
   val w=tabs.getOrNull(current)?.web; if(w!=null&&w.canGoBack())w.goBack() else finish()}})
  val incoming=intent?.dataString
  openTab(incoming?:assetUrl("newtab.html"),false)
 }
 override fun onNewIntent(i:Intent){super.onNewIntent(i); i.dataString?.let{openTab(it,false)}}
 private fun btn(label:String,click:(View)->Unit)=TextView(this).apply{text=label;textSize=18f;gravity=Gravity.CENTER;setTextColor(fg());contentDescription=label;setOnClickListener(click)}
 private fun rippleBg():android.graphics.drawable.Drawable?{val tv=android.util.TypedValue()
  theme.resolveAttribute(android.R.attr.selectableItemBackgroundBorderless,tv,true)
  return if(tv.resourceId!=0)ContextCompat.getDrawable(this,tv.resourceId) else null}
 // 24dp vector icon button; tinted fg() so the in-app dark toggle applies
 // (refresh() re-tints back/forward muted() when they cannot navigate).
 private fun iconBtn(res:Int,desc:String,click:(View)->Unit)=ImageButton(this).apply{
  setImageResource(res);contentDescription=desc;setColorFilter(fg());background=rippleBg()
  scaleType=ImageView.ScaleType.CENTER;setOnClickListener(click)}
 private fun toolbar():View{val bar=LinearLayout(this).apply{orientation=LinearLayout.HORIZONTAL;gravity=Gravity.CENTER_VERTICAL;setBackgroundColor(bg())}
  bar.addView(iconBtn(R.drawable.ic_home,"Home"){load(assetUrl("newtab.html"))},LinearLayout.LayoutParams(dp(52),dp(48)))
  val pillBox=LinearLayout(this).apply{orientation=LinearLayout.HORIZONTAL;gravity=Gravity.CENTER_VERTICAL
   background=GradientDrawable().apply{cornerRadius=dp(24).toFloat();setColor(pill())};setPadding(dp(14),0,dp(2),0)}
  pillBox.addView(ImageView(this).apply{setImageResource(R.drawable.ic_search);setColorFilter(muted())
   scaleType=ImageView.ScaleType.FIT_CENTER;importantForAccessibility=View.IMPORTANT_FOR_ACCESSIBILITY_NO},
   LinearLayout.LayoutParams(dp(20),dp(20)))
  address=EditText(this).apply{hint="Search or type a URL";textSize=16f;isSingleLine=true;setTextColor(fg());setHintTextColor(muted())
   imeOptions=EditorInfo.IME_ACTION_GO;inputType=android.text.InputType.TYPE_TEXT_VARIATION_URI
   background=null;setPadding(dp(10),0,dp(4),0)
   setOnEditorActionListener{_,a,_ -> if(a==EditorInfo.IME_ACTION_GO){load(parse(text.toString()));true}else false}
   setOnFocusChangeListener{_,f->if(f)selectAll()}}
  pillBox.addView(address,LinearLayout.LayoutParams(0,dp(48),1f))
  pillBox.addView(iconBtn(R.drawable.ic_star,"Add bookmark"){bookmarkCurrent()},LinearLayout.LayoutParams(dp(44),dp(48)))
  bar.addView(pillBox,LinearLayout.LayoutParams(0,dp(48),1f))
  bar.addView(iconBtn(R.drawable.ic_more_vert,"Menu"){showMenu(it)},LinearLayout.LayoutParams(dp(48),dp(48))); return bar}
 private fun bottomBar():View{val wrap=LinearLayout(this).apply{orientation=LinearLayout.VERTICAL;setBackgroundColor(bg())}
  wrap.addView(View(this).apply{setBackgroundColor(if(dark)Color.rgb(60,64,67) else Color.rgb(218,220,224))},
   LinearLayout.LayoutParams(-1,dp(1)))
  val bar=LinearLayout(this).apply{orientation=LinearLayout.HORIZONTAL;gravity=Gravity.CENTER}
  backBtn=iconBtn(R.drawable.ic_arrow_back,"Back"){tabs.getOrNull(current)?.web?.let{if(it.canGoBack())it.goBack()}}
  bar.addView(backBtn,LinearLayout.LayoutParams(0,dp(55),1f))
  fwdBtn=iconBtn(R.drawable.ic_arrow_forward,"Forward"){tabs.getOrNull(current)?.web?.let{if(it.canGoForward())it.goForward()}}
  bar.addView(fwdBtn,LinearLayout.LayoutParams(0,dp(55),1f))
  bar.addView(iconBtn(R.drawable.ic_add,"New tab"){openTab(assetUrl("newtab.html"),false)},LinearLayout.LayoutParams(0,dp(55),1f))
  tabSlot=FrameLayout(this).apply{background=rippleBg();contentDescription="Tabs";isClickable=true;isFocusable=true
   setOnClickListener{showTabs()}}
  tabsBtn=TextView(this).apply{textSize=13f;typeface=Typeface.DEFAULT_BOLD;gravity=Gravity.CENTER;setTextColor(fg())
   background=GradientDrawable().apply{cornerRadius=dp(6).toFloat();setColor(Color.TRANSPARENT);setStroke(dp(2),fg())}}
  tabSlot.addView(tabsBtn,FrameLayout.LayoutParams(dp(22),dp(22),Gravity.CENTER))
  bar.addView(tabSlot,LinearLayout.LayoutParams(0,dp(55),1f))
  bar.addView(iconBtn(R.drawable.ic_more_vert,"Menu"){showMenu(it)},LinearLayout.LayoutParams(0,dp(55),1f))
  wrap.addView(bar,LinearLayout.LayoutParams(-1,dp(55))); return wrap}
 private fun buildFindBar():LinearLayout{val bar=LinearLayout(this).apply{orientation=LinearLayout.HORIZONTAL;gravity=Gravity.CENTER_VERTICAL;setBackgroundColor(bg());visibility=View.GONE}
  findInput=EditText(this).apply{hint="Find in page";isSingleLine=true;setTextColor(fg());imeOptions=EditorInfo.IME_ACTION_SEARCH
   setOnEditorActionListener{_,_,_->doFind();true}
   addTextChangedListener(object:android.text.TextWatcher{override fun afterTextChanged(s:android.text.Editable?){doFind()}
    override fun beforeTextChanged(s:CharSequence?,a:Int,b:Int,c:Int){};override fun onTextChanged(s:CharSequence?,a:Int,b:Int,c:Int){}})}
  bar.addView(findInput,LinearLayout.LayoutParams(0,dp(48),1f))
  findCount=TextView(this).apply{setTextColor(fg())}; bar.addView(findCount,LinearLayout.LayoutParams(dp(64),dp(48)))
  bar.addView(btn("↑"){tabs.getOrNull(current)?.web?.findNext(false)},LinearLayout.LayoutParams(dp(44),dp(48)))
  bar.addView(btn("↓"){tabs.getOrNull(current)?.web?.findNext(true)},LinearLayout.LayoutParams(dp(44),dp(48)))
  bar.addView(btn("✕"){hideFind()},LinearLayout.LayoutParams(dp(44),dp(48))); return bar}
 private fun doFind(){tabs.getOrNull(current)?.web?.findAllAsync(findInput.text.toString())}
 private fun hideFind(){findBar.visibility=View.GONE;tabs.getOrNull(current)?.web?.clearMatches()}
 private fun parse(input:String):String{val t=input.trim(); if(t.isEmpty())return assetUrl("newtab.html")
  if(t.contains("://")||t.startsWith("about:")||t.startsWith("data:"))return t
  if(!t.contains(' ')&&t.contains('.'))return "https://$t"
  return "https://duckduckgo.com/?q="+Uri.encode(t)}
 private fun assetUrl(n:String)="https://appassets.androidplatform.net/assets/$n"
 // Internal pages (home/new tab, settings, ...) have no web address:
 // leave the omnibox empty so its hint shows, like Chrome's new tab.
 private fun display(u:String):String{
  if(u.isBlank()||u=="about:blank"||u.startsWith(assetUrl("")))return ""
  return u.removePrefix("https://").removePrefix("http://").removeSuffix("/")}
 private fun list(key:String):JSONArray=try{JSONArray(prefs.getString(key,"[]"))}catch(e:Exception){JSONArray()}
 private fun saveList(key:String,a:JSONArray){prefs.edit().putString(key,a.toString()).apply()}
 private fun addEntry(key:String,title:String,url:String){if(url.contains("appassets"))return;val a=list(key)
  for(i in a.length()-1 downTo 0)if(a.optJSONObject(i)?.optString("url")==url)a.remove(i)
  a.put(JSONObject().put("title",title).put("url",url).put("time",System.currentTimeMillis()))
  while(a.length()>500)a.remove(0); saveList(key,a)}
 @SuppressLint("SetJavaScriptEnabled")
 private fun newWebView(incognito:Boolean):WebView{val web=WebView(this)
  web.settings.apply{javaScriptEnabled=true;domStorageEnabled=true;databaseEnabled=true;builtInZoomControls=true;displayZoomControls=false
   loadWithOverviewMode=true;useWideViewPort=true;textZoom=zoom;mediaPlaybackRequiresUserGesture=true
   javaScriptCanOpenWindowsAutomatically=true;setSupportMultipleWindows(true)}
  if(incognito){web.settings.cacheMode=WebSettings.LOAD_NO_CACHE}
  if(WebViewFeature.isFeatureSupported(WebViewFeature.ALGORITHMIC_DARKENING))
   WebSettingsCompat.setAlgorithmicDarkeningAllowed(web.settings,dark)
  web.webViewClient=object:WebViewClient(){
   override fun shouldInterceptRequest(v:WebView,r:WebResourceRequest)=assets.shouldInterceptRequest(r.url)
   override fun shouldOverrideUrlLoading(v:WebView,r:WebResourceRequest):Boolean{val u=r.url.toString()
    if(u.startsWith("http")||u.contains("appassets"))return false
    return try{startActivity(Intent(Intent.ACTION_VIEW,Uri.parse(u)));true}catch(e:Exception){true}}
   override fun onPageStarted(v:WebView,url:String,f:Bitmap?){val t=tabs.getOrNull(current)?:return; if(t.web!==v)return
    address.setText(display(url)); refresh()}
   override fun doUpdateVisitedHistory(v:WebView,url:String,isReload:Boolean){
    if(tabs.getOrNull(current)?.web===v)refresh()}
   override fun onPageFinished(v:WebView,url:String){val t=tabs.getOrNull(current)?:return; if(t.web!==v)return
    address.setText(display(url)); v.title?.takeIf{it.isNotBlank()}?.let{t.title=it;if(!t.incognito)addEntry("history",it,url)}; refresh()
    v.postDelayed({if(tabs.getOrNull(current)?.web===v)captureThumb(t)},350)}
   override fun onReceivedSslError(v:WebView,h:SslErrorHandler,e:android.net.http.SslError){
    AlertDialog.Builder(this@MainActivity).setTitle("Certificate problem").setMessage("This site's certificate is not trusted. Continue anyway?")
     .setPositiveButton("Continue"){_,_->h.proceed()}.setNegativeButton("Go back"){_,_->h.cancel()}.show()}}
  web.webChromeClient=object:WebChromeClient(){
   override fun onProgressChanged(v:WebView,p:Int){if(tabs.getOrNull(current)?.web===v){progress.progress=p;progress.visibility=if(p in 1..99)View.VISIBLE else View.GONE}}
   override fun onReceivedTitle(v:WebView,t:String?){tabs.firstOrNull{it.web===v}?.title=t?:""}
   override fun onReceivedIcon(v:WebView,icon:Bitmap?){tabs.firstOrNull{it.web===v}?.favicon=icon}
   override fun onCreateWindow(v:WebView,isDialog:Boolean,isUserGesture:Boolean,resultMsg:Message):Boolean{
    val t=tabs.getOrNull(current); openTab("about:blank",t?.incognito?:false)
    val transport=resultMsg.obj as WebView.WebViewTransport; transport.webView=tabs.last().web; resultMsg.sendToTarget(); return true}
   override fun onShowFileChooser(v:WebView,cb:ValueCallback<Array<Uri>>,params:FileChooserParams):Boolean{
    fileCallback?.onReceiveValue(null); fileCallback=cb
    return try{filePicker.launch(params.createIntent());true}catch(e:Exception){fileCallback=null;false}}
   override fun onPermissionRequest(req:PermissionRequest){runOnUiThread{
    AlertDialog.Builder(this@MainActivity).setTitle("Site permission").setMessage("${req.origin} wants: ${req.resources.joinToString()}")
     .setPositiveButton("Allow"){_,_->req.grant(req.resources)}.setNegativeButton("Block"){_,_->req.deny()}.show()}}
   override fun onGeolocationPermissionsShowPrompt(origin:String,cb:GeolocationPermissions.Callback){
    AlertDialog.Builder(this@MainActivity).setTitle("Location").setMessage("$origin wants your location")
     .setPositiveButton("Allow"){_,_->cb.invoke(origin,true,false)}.setNegativeButton("Block"){_,_->cb.invoke(origin,false,false)}.show()}}
  web.setDownloadListener{url,ua,cd,mime,_ -> download(url,ua,cd,mime)}
  web.setFindListener{active,total,_ -> findCount.text=if(total==0)"0/0" else "${active+1}/$total"}
  return web}
 private fun applyDesktop(t:Tab){t.web.settings.userAgentString=if(t.desktop)
   "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36" else null
  t.web.settings.useWideViewPort=true; t.web.reload()}
 private fun openTab(url:String,incognito:Boolean){val web=newWebView(incognito);val t=Tab(web,if(incognito)"Incognito Tab" else "New Tab",incognito,desktopDefault)
  tabs.add(t); pages.addView(web,FrameLayout.LayoutParams(-1,-1)); selectTab(tabs.lastIndex)
  if(t.desktop)applyDesktop(t); if(url!="about:blank")web.loadUrl(url)}
 private fun selectTab(i:Int){if(i !in tabs.indices)return
  if(i!=current)tabs.getOrNull(current)?.let{captureThumb(it)};current=i
  tabs.forEachIndexed{j,t->t.web.visibility=if(j==i)View.VISIBLE else View.GONE}
  address.setText(display(tabs[i].web.url?:"")); refresh()}
 private fun closeTab(i:Int){if(i !in tabs.indices)return;val r=tabs.removeAt(i);pages.removeView(r.web);r.web.destroy()
  if(tabs.isEmpty())openTab(assetUrl("newtab.html"),false) else selectTab(minOf(i,tabs.lastIndex))}
 private fun refresh(){tabsBtn.text=tabs.size.toString();tabSlot.contentDescription="Tabs: ${tabs.size}"
  val w=tabs.getOrNull(current)?.web
  backBtn.isEnabled=w?.canGoBack()==true;backBtn.setColorFilter(if(backBtn.isEnabled)fg() else muted())
  fwdBtn.isEnabled=w?.canGoForward()==true;fwdBtn.setColorFilter(if(fwdBtn.isEnabled)fg() else muted())}
 private fun bookmarkCurrent(){val t=tabs.getOrNull(current)?:return
  t.web.url?.let{u->addEntry("bookmarks",t.title,u);toast("Bookmarked")}}
 private fun load(u:String){tabs.getOrNull(current)?.web?.loadUrl(u)}
 // Snapshot the visible page for its tab-grid card. Incognito pages are
 // never captured, so a private tab's card shows a placeholder instead.
 private fun captureThumb(t:Tab){if(t.incognito)return; val w=t.web.width; val h=t.web.height
  if(w<=0||h<=0||t.web.visibility!=View.VISIBLE)return
  try{val scale=minOf(1f,420f/w); val bmp=Bitmap.createBitmap((w*scale).toInt().coerceAtLeast(1),
    (h*scale).toInt().coerceAtLeast(1),Bitmap.Config.ARGB_8888)
   val canvas=Canvas(bmp); canvas.scale(scale,scale); t.web.draw(canvas); t.thumb=bmp}catch(e:Exception){}}
 private fun rounded(color:Int,radius:Int)=GradientDrawable().apply{cornerRadius=dp(radius).toFloat();setColor(color)}
 // Chrome-style tab switcher (owner screenshot 2026-12-23): full screen,
 // "+" new-tab button, tab-count / grid pill and overflow on top, a
 // "Search your tabs" pill, then a two-column grid of cards. Each card
 // is favicon + title + close over a page thumbnail; the current tab's
 // card is filled with the light-blue selected colour.
 private fun showTabs(){
  tabs.getOrNull(current)?.let{captureThumb(it)}
  val pageBg=if(dark)Color.rgb(19,19,20) else Color.rgb(248,249,250)
  val cardBg=if(dark)Color.rgb(53,54,58) else Color.WHITE
  val chipBg=if(dark)Color.rgb(69,71,75) else Color.rgb(232,234,237)
  val searchBg=if(dark)Color.rgb(53,54,58) else Color.rgb(232,234,237)
  val selBg=if(dark)Color.rgb(168,199,250) else Color.rgb(211,227,253)
  val selFg=Color.rgb(19,19,20)
  val dlg=Dialog(this)
  val rootBox=LinearLayout(this).apply{orientation=LinearLayout.VERTICAL;setBackgroundColor(pageBg)
   setPadding(dp(16),dp(12),dp(16),dp(16))}
  rootBox.setOnApplyWindowInsetsListener{v,i->
   if(Build.VERSION.SDK_INT>=30){val b=i.getInsets(WindowInsets.Type.statusBars() or WindowInsets.Type.navigationBars())
    v.setPadding(dp(16)+b.left,dp(12)+b.top,dp(16)+b.right,dp(16)+b.bottom)}
   else @Suppress("DEPRECATION") v.setPadding(dp(16),dp(12)+i.systemWindowInsetTop,dp(16),dp(16)+i.systemWindowInsetBottom); i}
  var cols=2; var query=""
  val gridBox=LinearLayout(this).apply{orientation=LinearLayout.VERTICAL}
  lateinit var rebuild:()->Unit
  // Header: + | count/grid pill | overflow
  val header=LinearLayout(this).apply{orientation=LinearLayout.HORIZONTAL;gravity=Gravity.CENTER_VERTICAL}
  header.addView(ImageButton(this).apply{setImageResource(R.drawable.ic_add);contentDescription="New tab"
   setColorFilter(selFg);background=rounded(selBg,16);scaleType=ImageView.ScaleType.CENTER
   setOnClickListener{dlg.dismiss();openTab(assetUrl("newtab.html"),false)}},
   LinearLayout.LayoutParams(dp(52),dp(52)))
  header.addView(View(this),LinearLayout.LayoutParams(0,dp(1),1f))
  val pillBox=LinearLayout(this).apply{orientation=LinearLayout.HORIZONTAL;gravity=Gravity.CENTER_VERTICAL
   background=rounded(cardBg,28);setPadding(dp(4),dp(4),dp(4),dp(4))}
  val countChip=FrameLayout(this).apply{background=rounded(chipBg,24);contentDescription="Tabs: ${tabs.size}"}
  countChip.addView(TextView(this).apply{text=tabs.size.toString();textSize=14f;typeface=Typeface.DEFAULT_BOLD
   gravity=Gravity.CENTER;setTextColor(fg());setPadding(dp(7),dp(2),dp(7),dp(2))
   background=GradientDrawable().apply{cornerRadius=dp(6).toFloat();setColor(Color.TRANSPARENT);setStroke(dp(2),fg())}},
   FrameLayout.LayoutParams(-2,-2,Gravity.CENTER))
  pillBox.addView(countChip,LinearLayout.LayoutParams(dp(60),dp(48)))
  val gridBtn=ImageButton(this).apply{setImageResource(R.drawable.ic_grid);contentDescription="Toggle grid columns"
   setColorFilter(fg());background=null;scaleType=ImageView.ScaleType.CENTER
   setOnClickListener{cols=if(cols==2)3 else 2;rebuild()}}
  pillBox.addView(gridBtn,LinearLayout.LayoutParams(dp(60),dp(48)))
  header.addView(pillBox,LinearLayout.LayoutParams(-2,dp(56)))
  header.addView(View(this),LinearLayout.LayoutParams(0,dp(1),1f))
  header.addView(ImageButton(this).apply{setImageResource(R.drawable.ic_more_vert);contentDescription="More options"
   setColorFilter(fg());background=rippleBg();scaleType=ImageView.ScaleType.CENTER
   setOnClickListener{dlg.dismiss();sheet("",listOf("New private tab","Close all tabs")){w->when(w){
    0->openTab(assetUrl("newtab.html"),true)
    1->{while(tabs.size>1)closeTab(tabs.lastIndex);closeTab(0)}}}}},
   LinearLayout.LayoutParams(dp(48),dp(52)))
  rootBox.addView(header,LinearLayout.LayoutParams(-1,dp(56)))
  // Search your tabs
  val search=EditText(this).apply{hint="Search your tabs";textSize=18f;isSingleLine=true
   setTextColor(fg());setHintTextColor(muted());background=rounded(searchBg,28)
   setPadding(dp(22),0,dp(22),0);imeOptions=EditorInfo.IME_ACTION_SEARCH
   addTextChangedListener(object:android.text.TextWatcher{
    override fun afterTextChanged(s:android.text.Editable?){query=s?.toString()?.trim()?.lowercase()?:"";rebuild()}
    override fun beforeTextChanged(s:CharSequence?,a:Int,b:Int,c:Int){}
    override fun onTextChanged(s:CharSequence?,a:Int,b:Int,c:Int){}})}
  rootBox.addView(search,LinearLayout.LayoutParams(-1,dp(56)).apply{topMargin=dp(16)})
  rootBox.addView(ScrollView(this).apply{addView(gridBox);isVerticalScrollBarEnabled=false},
   LinearLayout.LayoutParams(-1,0,1f).apply{topMargin=dp(16)})
  fun card(i:Int):View{val t=tabs[i]; val sel=i==current
   val title=(if(t.incognito)"Private · " else "")+t.title.ifBlank{t.web.url?:"New Tab"}
   val box=LinearLayout(this).apply{orientation=LinearLayout.VERTICAL;isClickable=true;isFocusable=true
    background=rounded(if(sel)selBg else cardBg,24);contentDescription=title
    setOnClickListener{dlg.dismiss();selectTab(i)}}
   val head=LinearLayout(this).apply{orientation=LinearLayout.HORIZONTAL;gravity=Gravity.CENTER_VERTICAL
    setPadding(dp(12),0,dp(2),0)}
   val fav=t.favicon
   if(fav!=null)head.addView(ImageView(this).apply{setImageBitmap(fav);scaleType=ImageView.ScaleType.FIT_CENTER
    importantForAccessibility=View.IMPORTANT_FOR_ACCESSIBILITY_NO},LinearLayout.LayoutParams(dp(24),dp(24)))
   else head.addView(TextView(this).apply{text=title.trim().firstOrNull()?.uppercase()?:"M";textSize=13f
    typeface=Typeface.DEFAULT_BOLD;gravity=Gravity.CENTER;setTextColor(if(sel)selFg else fg())
    background=GradientDrawable().apply{shape=GradientDrawable.OVAL;setColor(if(sel)Color.WHITE else chipBg)}
    importantForAccessibility=View.IMPORTANT_FOR_ACCESSIBILITY_NO},LinearLayout.LayoutParams(dp(24),dp(24)))
   head.addView(TextView(this).apply{text=title;textSize=17f;isSingleLine=true
    ellipsize=android.text.TextUtils.TruncateAt.END;setTextColor(if(sel)selFg else fg())
    setPadding(dp(10),0,dp(2),0)},LinearLayout.LayoutParams(0,-2,1f))
   head.addView(ImageButton(this).apply{setImageResource(R.drawable.ic_close)
    contentDescription="Close tab: $title";setColorFilter(if(sel)selFg else fg());background=rippleBg()
    scaleType=ImageView.ScaleType.CENTER
    setOnClickListener{closeTab(i);if(tabs.size==1&&query.isEmpty())dlg.dismiss() else rebuild()}},
    LinearLayout.LayoutParams(dp(44),dp(48)))
   box.addView(head,LinearLayout.LayoutParams(-1,dp(52)))
   val thumbBox=FrameLayout(this).apply{background=rounded(if(dark)Color.rgb(32,33,36) else Color.rgb(241,243,244),18)
    clipToOutline=true;outlineProvider=object:ViewOutlineProvider(){
     override fun getOutline(v:View,o:Outline){o.setRoundRect(0,0,v.width,v.height,dp(18).toFloat())}}}
   val bmp=t.thumb
   if(bmp!=null&&!t.incognito){
    // Top crop: the card shows the top of the page, like Chrome.
    val cropH=minOf(bmp.height,(bmp.width*1.05f).toInt().coerceAtLeast(1))
    val cropped=try{Bitmap.createBitmap(bmp,0,0,bmp.width,cropH)}catch(e:Exception){bmp}
    thumbBox.addView(ImageView(this).apply{setImageBitmap(cropped);scaleType=ImageView.ScaleType.CENTER_CROP
     importantForAccessibility=View.IMPORTANT_FOR_ACCESSIBILITY_NO},FrameLayout.LayoutParams(-1,-1))
   }else{
    thumbBox.addView(TextView(this).apply{text=if(t.incognito)"Private tab" else display(t.web.url?:"").ifBlank{"New Tab"}
     textSize=15f;gravity=Gravity.CENTER;setTextColor(muted());setPadding(dp(12),dp(12),dp(12),dp(12))},
     FrameLayout.LayoutParams(-1,-1))
   }
   box.addView(thumbBox,LinearLayout.LayoutParams(-1,0,1f).apply{
    leftMargin=dp(8);rightMargin=dp(8);bottomMargin=dp(8)})
   return box}
  rebuild={
   gridBox.removeAllViews()
   val shown=tabs.indices.filter{i->query.isEmpty()||tabs[i].title.lowercase().contains(query)||
    (tabs[i].web.url?:"").lowercase().contains(query)}
   if(shown.isEmpty())gridBox.addView(TextView(this).apply{text="No tabs match \"$query\"";textSize=16f
    setTextColor(muted());gravity=Gravity.CENTER;setPadding(0,dp(48),0,dp(48))},
    LinearLayout.LayoutParams(-1,-2))
   var r=0
   while(r<shown.size){val row=LinearLayout(this).apply{orientation=LinearLayout.HORIZONTAL}
    for(c in 0 until cols){val idx=r+c
     if(idx<shown.size)row.addView(card(shown[idx]),
      LinearLayout.LayoutParams(0,dp(if(cols==2)238 else 190),1f).apply{
       if(c>0)leftMargin=dp(12)})
     else row.addView(View(this),LinearLayout.LayoutParams(0,dp(1),1f).apply{
      if(c>0)leftMargin=dp(12)})}
    gridBox.addView(row,LinearLayout.LayoutParams(-1,-2).apply{if(r>0)topMargin=dp(12)})
    r+=cols}
  }
  rebuild()
  dlg.requestWindowFeature(Window.FEATURE_NO_TITLE)
  dlg.setContentView(rootBox)
  dlg.window?.apply{setLayout(-1,-1);setBackgroundDrawable(android.graphics.drawable.ColorDrawable(pageBg))
   setDimAmount(0f);statusBarColor=pageBg;navigationBarColor=pageBg}
  dlg.show()}
 private fun showList(key:String,title:String){val a=list(key);val items=(a.length()-1 downTo 0).map{a.optJSONObject(it)}
  if(items.isEmpty()){toast("No $title yet");return}
  val labels=items.map{(it?.optString("title")?:"")+"\n"+(it?.optString("url")?:"")}.toMutableList(); labels.add("Clear all")
  sheet(title,labels){w->if(w==items.size){saveList(key,JSONArray());toast("$title cleared")}
   else items[w]?.optString("url")?.let{load(it)}}}

 // v0.5 sheet: rounded card anchored to the bottom, 52dp rows.
 private fun sheet(title:String,items:List<String>,pick:(Int)->Unit){
  val dlg=AlertDialog.Builder(this).create()
  val box=LinearLayout(this).apply{orientation=LinearLayout.VERTICAL
   background=GradientDrawable().apply{cornerRadius=dp(24).toFloat();setColor(bg())}
   setPadding(dp(8),dp(16),dp(8),dp(16))}
  if(title.isNotEmpty())box.addView(TextView(this).apply{text=title;textSize=18f;setTextColor(fg());setPadding(dp(16),0,dp(16),dp(8))})
  val list=LinearLayout(this).apply{orientation=LinearLayout.VERTICAL}
  items.forEachIndexed{i,label->
   list.addView(TextView(this).apply{text=label;textSize=16f;setTextColor(fg());gravity=Gravity.CENTER_VERTICAL
    setPadding(dp(16),0,dp(16),0);setOnClickListener{dlg.dismiss();pick(i)}},
    LinearLayout.LayoutParams(-1,dp(52)))}
  box.addView(ScrollView(this).apply{addView(list)},LinearLayout.LayoutParams(-1,-2))
  dlg.setView(box); dlg.show()
  dlg.window?.apply{setGravity(Gravity.BOTTOM);setLayout(-1,-2);setBackgroundDrawableResource(android.R.color.transparent)}}
 private fun toast(m:String)=Toast.makeText(this,m,Toast.LENGTH_SHORT).show()
 private fun showMenu(anchor:View){val t=tabs.getOrNull(current)
  val items=listOf("New tab","New incognito tab","History","Downloads","Bookmarks","☆ Add bookmark","Share","Find in page",
   "Desktop site: ${if(t?.desktop==true)"On" else "Off"}","Zoom: $zoom%","Dark mode: ${if(dark)"On" else "Off"}",
   "Site permissions","Clear browsing data","Settings","Help & feedback","About Mithu")
  sheet("",items){id->when(id){
   0->openTab(assetUrl("newtab.html"),false);1->openTab(assetUrl("newtab.html"),true)
   2->showList("history","History");3->showDownloads();4->showList("bookmarks","Bookmarks")
   5->bookmarkCurrent()
   6->share();7->{findBar.visibility=View.VISIBLE;findInput.requestFocus()}
   8->{t?.let{x->x.desktop=!x.desktop;applyDesktop(x)}}
   9->showZoom();10->{dark=!dark;prefs.edit().putBoolean("dark",dark).apply();recreate()}
   11->showPermissions();12->clearData();13->showSettings();14->load(assetUrl("settings.html"));15->showAbout()}}}
 private fun share(){val u=tabs.getOrNull(current)?.web?.url?:return
  startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).apply{type="text/plain";putExtra(Intent.EXTRA_TEXT,u)
   putExtra(Intent.EXTRA_SUBJECT,tabs[current].title)},"Share"))}
 private fun showZoom(){val opts=arrayOf(50,75,90,100,110,125,150,200)
  sheet("Text zoom",opts.map{"$it%"}){w->zoom=opts[w];prefs.edit().putInt("zoom",zoom).apply();tabs.forEach{it.web.settings.textZoom=zoom}}}
 private fun showPermissions(){val origin=tabs.getOrNull(current)?.web?.url?:""
  AlertDialog.Builder(this).setTitle("Site permissions").setMessage("Site: $origin\n\nCamera, microphone and location are asked per site when requested. Downloads go to the Downloads folder.")
   .setPositiveButton("App settings"){_,_->startActivity(Intent(android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS,Uri.parse("package:$packageName")))}
   .setNegativeButton("Close",null).show()}
 private fun clearData(){AlertDialog.Builder(this).setTitle("Clear browsing data")
  .setMessage("History, cookies, cache and site data will be cleared.")
  .setPositiveButton("Clear"){_,_->saveList("history",JSONArray());CookieManager.getInstance().removeAllCookies(null)
   WebStorage.getInstance().deleteAllData();tabs.forEach{it.web.clearCache(true);it.web.clearHistory()};toast("Cleared")}
  .setNegativeButton("Cancel",null).show()}
 private fun showSettings(){val labels=listOf("Dark mode: ${if(dark)"On" else "Off"}","Desktop site by default: ${if(desktopDefault)"On" else "Off"}",
   "Text zoom: $zoom%","Search engine: DuckDuckGo","Clear browsing data","About Mithu")
  sheet("Settings",labels){w->when(w){
   0->{dark=!dark;prefs.edit().putBoolean("dark",dark).apply();recreate()}
   1->{desktopDefault=!desktopDefault;prefs.edit().putBoolean("desktop",desktopDefault).apply();toast("Saved")}
   2->showZoom();3->toast("DuckDuckGo");4->clearData();5->showAbout()}}}
 private fun showDownloads(){val a=list("downloads");val items=(a.length()-1 downTo 0).map{a.optJSONObject(it)}
  if(items.isEmpty()){toast("No downloads yet");return}
  sheet("Downloads",items.map{it?.optString("title")?:""}){_->
   try{startActivity(Intent(DownloadManager.ACTION_VIEW_DOWNLOADS))}catch(e:Exception){toast("Open Files > Downloads")}}}
 private fun download(url:String,ua:String?,cd:String?,mime:String?){
  val name=URLUtil.guessFileName(url,cd,mime)
  try{val req=DownloadManager.Request(Uri.parse(url)).setTitle(name).setMimeType(mime)
    .setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED)
    .setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS,name)
   ua?.let{req.addRequestHeader("User-Agent",it)}
   CookieManager.getInstance().getCookie(url)?.let{req.addRequestHeader("Cookie",it)}
   (getSystemService(Context.DOWNLOAD_SERVICE) as DownloadManager).enqueue(req)
   addEntry("downloads",name,url); toast("Downloading $name")
  }catch(e:Exception){toast("Download failed")}}
 private fun showAbout(){
  val version=try{packageManager.getPackageInfo(packageName,0).versionName}catch(e:Exception){"0.3.6"}
  val box=LinearLayout(this).apply{orientation=LinearLayout.VERTICAL;setPadding(dp(24),dp(16),dp(24),dp(8));gravity=android.view.Gravity.CENTER_HORIZONTAL}
  box.addView(ImageView(this).apply{setImageResource(resources.getIdentifier("ic_launcher","mipmap",packageName))},LinearLayout.LayoutParams(dp(96),dp(96)))
  box.addView(TextView(this).apply{text="Mithu";textSize=24f;gravity=android.view.Gravity.CENTER})
  box.addView(TextView(this).apply{text="Version $version\nLightweight, fast, powerful browser.\n\nDeveloper: Foisal Islam\nWebsite: github.com/foisalislambd/mithu\nLicence: Apache-2.0\n\nCopyright © 2026 Foisal Islam";gravity=android.view.Gravity.CENTER})
  AlertDialog.Builder(this).setTitle("About Mithu").setView(box)
   .setPositiveButton("Website"){_,_->load("https://github.com/foisalislambd/mithu")}
   .setNeutralButton("Licence"){_,_->load("https://www.apache.org/licenses/LICENSE-2.0")}
   .setNegativeButton("Close",null).show()}
}
