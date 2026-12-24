package org.mithu.lite
import android.app.*
import android.content.*
import android.graphics.*
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.*
import android.system.ErrnoException
import android.system.Os
import android.view.*
import android.view.inputmethod.EditorInfo
import android.widget.*
import androidx.activity.OnBackPressedCallback
import androidx.appcompat.app.AppCompatActivity
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.ComposeView
import androidx.core.content.ContextCompat
import org.json.*
import org.servo.servoview.LoadingState
import org.servo.servoview.Servo
import org.servo.servoview.ServoNavigator
/**
 * Mithu (Servo edition) mobile shell, v0.5 UI: top Home/address/Menu bar
 * and a 56dp bottom bar (Back, Forward, New tab, tab count, Menu), menu
 * sheet, tab list and management screens in the v0.5 palette.
 *
 * Pages are rendered by the real Servo engine (org.servo.servoview from
 * the pinned Servo Android AAR, libservoshell.so), not by the system
 * WebView; that is the Lite flavor's engine. The Servo embedding API
 * exposes one surface, so tabs share that surface: switching a tab
 * navigates it to the tab's URL, and back/forward walk Servo's own
 * session history. Private tabs only suppress history recording; Servo
 * storage is shared. Find-in-page, text zoom, desktop UA, downloads,
 * file upload and per-site permission prompts have no Servo embedding
 * API yet, so those menu rows say so instead of faking it.
 */
class MainActivity : AppCompatActivity(), Servo.Client {
 private class Tab(var url:String,var title:String,val incognito:Boolean)
 private lateinit var address:EditText; private lateinit var tabsBtn:TextView
 private lateinit var backBtn:ImageButton; private lateinit var fwdBtn:ImageButton; private lateinit var tabSlot:FrameLayout
 private lateinit var progress:ProgressBar; private lateinit var pages:FrameLayout
 private lateinit var newTabPage:ScrollView
 private val navigator=ServoNavigator()
 private val tabs=mutableListOf<Tab>(); private var current=-1
 private val prefs by lazy{getSharedPreferences("mithu",MODE_PRIVATE)}
 private var dark=false
 private fun dp(v:Int)=(v*resources.displayMetrics.density).toInt()
 private fun bg()=if(dark)Color.rgb(41,42,45)else Color.WHITE
 private fun fg()=if(dark)Color.rgb(232,234,237)else Color.rgb(32,33,36)
 private fun muted()=if(dark)Color.rgb(189,193,198)else Color.rgb(83,91,102)
 private fun card()=if(dark)Color.rgb(54,57,64)else Color.rgb(246,248,251)
 private fun pill()=if(dark)Color.rgb(57,59,64)else Color.rgb(239,243,250)
 override fun onCreate(s:Bundle?){super.onCreate(s)
  dark=prefs.getBoolean("dark",false)
  // Same hosts-file hook servoshell sets before Servo starts.
  try{Os.setenv("HOST_FILE",getExternalFilesDir("")!!.toPath().resolve("android_hosts").toString(),false)}
  catch(e:ErrnoException){e.printStackTrace()}
  val root=LinearLayout(this).apply{orientation=LinearLayout.VERTICAL;setBackgroundColor(bg())}
  root.setOnApplyWindowInsetsListener{v,i->
   if(Build.VERSION.SDK_INT>=30){val b=i.getInsets(WindowInsets.Type.statusBars() or WindowInsets.Type.navigationBars() or WindowInsets.Type.displayCutout());v.setPadding(b.left,b.top,b.right,b.bottom)}
   else @Suppress("DEPRECATION") v.setPadding(i.systemWindowInsetLeft,i.systemWindowInsetTop,i.systemWindowInsetRight,i.systemWindowInsetBottom); i}
  root.addView(toolbar(),LinearLayout.LayoutParams(-1,dp(56)))
  progress=ProgressBar(this,null,android.R.attr.progressBarStyleHorizontal).apply{isIndeterminate=true;visibility=View.GONE}
  root.addView(progress,LinearLayout.LayoutParams(-1,dp(3)))
  pages=FrameLayout(this); root.addView(pages,LinearLayout.LayoutParams(-1,0,1f))
  val incoming=intent?.dataString
  val servoView=ComposeView(this)
  servoView.setContent{
   Servo(experimentalModeEnabled=false,args=intent?.getStringExtra("servoargs"),
    initialUrl=incoming?:"about:blank",logStr=intent?.getStringExtra("servolog"),
    onLoadingStateChange={state->runOnUiThread{
     progress.visibility=if(state==LoadingState.Loading)View.VISIBLE else View.GONE
     if(state==LoadingState.Finished)recordHistory(); refresh()}},
    onTitleChange={title->runOnUiThread{
     tabs.getOrNull(current)?.let{if(it.url!="mithu://newtab")it.title=title}; refresh()}},
    onUrlChange={url->runOnUiThread{
     // The native new-tab page overlays the surface; engine callbacks
     // for the page underneath must not overwrite its tab or address.
     val t=tabs.getOrNull(current)
     if(t!=null&&t.url!="mithu://newtab"){t.url=url
      if(!address.hasFocus())address.setText(display(url))}
     refresh()}},
    client=this,navigator=navigator,modifier=Modifier.fillMaxSize())}
  pages.addView(servoView,FrameLayout.LayoutParams(-1,-1))
  newTabPage=ScrollView(this); pages.addView(newTabPage,FrameLayout.LayoutParams(-1,-1))
  root.addView(bottomBar(),LinearLayout.LayoutParams(-1,dp(56)))
  setContentView(root)
  onBackPressedDispatcher.addCallback(this,object:OnBackPressedCallback(true){override fun handleOnBackPressed(){
   if(navigator.canGoBack)navigator.back() else finish()}})
  openTab(incoming?:"mithu://newtab",false,load=false)
 }
 override fun onNewIntent(i:Intent){super.onNewIntent(i); i.dataString?.let{openTab(it,false)}}
 override fun onAlert(message:String){runOnUiThread{
  AlertDialog.Builder(this).setMessage(message).setPositiveButton("OK",null).show()}}
 private fun btn(label:String,click:(View)->Unit)=TextView(this).apply{text=label;textSize=18f;gravity=Gravity.CENTER;setTextColor(fg());contentDescription=label;setOnClickListener(click)}
 private fun rippleBg():android.graphics.drawable.Drawable?{val tv=android.util.TypedValue()
  theme.resolveAttribute(android.R.attr.selectableItemBackgroundBorderless,tv,true)
  return if(tv.resourceId!=0)ContextCompat.getDrawable(this,tv.resourceId) else null}
 private fun iconBtn(res:Int,desc:String,click:(View)->Unit)=ImageButton(this).apply{
  setImageResource(res);contentDescription=desc;setColorFilter(fg());background=rippleBg()
  scaleType=ImageView.ScaleType.CENTER;setOnClickListener(click)}
 private fun toolbar():View{val bar=LinearLayout(this).apply{orientation=LinearLayout.HORIZONTAL;gravity=Gravity.CENTER_VERTICAL;setBackgroundColor(bg())}
  bar.addView(iconBtn(R.drawable.ic_home,"Home"){load("mithu://newtab")},LinearLayout.LayoutParams(dp(52),dp(48)))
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
  backBtn=iconBtn(R.drawable.ic_arrow_back,"Back"){if(navigator.canGoBack)navigator.back()}
  bar.addView(backBtn,LinearLayout.LayoutParams(0,dp(55),1f))
  fwdBtn=iconBtn(R.drawable.ic_arrow_forward,"Forward"){if(navigator.canGoForward)navigator.forward()}
  bar.addView(fwdBtn,LinearLayout.LayoutParams(0,dp(55),1f))
  bar.addView(iconBtn(R.drawable.ic_add,"New tab"){openTab("mithu://newtab",false)},LinearLayout.LayoutParams(0,dp(55),1f))
  tabSlot=FrameLayout(this).apply{background=rippleBg();contentDescription="Tabs";isClickable=true;isFocusable=true
   setOnClickListener{showTabs()}}
  tabsBtn=TextView(this).apply{textSize=13f;typeface=Typeface.DEFAULT_BOLD;gravity=Gravity.CENTER;setTextColor(fg())
   background=GradientDrawable().apply{cornerRadius=dp(6).toFloat();setColor(Color.TRANSPARENT);setStroke(dp(2),fg())}}
  tabSlot.addView(tabsBtn,FrameLayout.LayoutParams(dp(22),dp(22),Gravity.CENTER))
  bar.addView(tabSlot,LinearLayout.LayoutParams(0,dp(55),1f))
  bar.addView(iconBtn(R.drawable.ic_more_vert,"Menu"){showMenu(it)},LinearLayout.LayoutParams(0,dp(55),1f))
  wrap.addView(bar,LinearLayout.LayoutParams(-1,dp(55))); return wrap}
 // Native new-tab page in the v0.5 design: wordmark, filled search pill,
 // 4-column shortcut grid with the bundled original icons, and Continue
 // browsing from real history. It overlays the Servo surface.
 private fun buildNewTab():View{
  val box=LinearLayout(this).apply{orientation=LinearLayout.VERTICAL;setBackgroundColor(bg())
   setPadding(dp(24),dp(40),dp(24),dp(24))}
  val head=LinearLayout(this).apply{orientation=LinearLayout.HORIZONTAL;gravity=Gravity.CENTER}
  val mark=try{BitmapFactory.decodeStream(assets.open("mark.png"))}catch(e:Exception){null}
  if(mark!=null)head.addView(ImageView(this).apply{setImageBitmap(mark)},LinearLayout.LayoutParams(dp(36),dp(36)))
  head.addView(TextView(this).apply{text=" Mithu";textSize=28f;typeface=Typeface.DEFAULT_BOLD;setTextColor(fg())})
  box.addView(head,LinearLayout.LayoutParams(-1,-2))
  val search=TextView(this).apply{text="Search or type a URL";textSize=16f;setTextColor(muted())
   gravity=Gravity.CENTER_VERTICAL;setPadding(dp(20),0,dp(20),0)
   background=GradientDrawable().apply{cornerRadius=dp(28).toFloat();setColor(pill())}
   setOnClickListener{address.requestFocus();address.selectAll()}}
  box.addView(search,LinearLayout.LayoutParams(-1,dp(56)).apply{topMargin=dp(28)})
  val shortcuts=listOf(
   Triple("YouTube","youtube","https://www.youtube.com"),Triple("GitHub","github","https://github.com"),
   Triple("Gmail","gmail","https://mail.google.com"),Triple("Drive","drive","https://drive.google.com"),
   Triple("Spotify","spotify","https://open.spotify.com"),Triple("Figma","figma","https://www.figma.com"),
   Triple("Maps","maps","https://maps.google.com"),Triple("Wikipedia","wikipedia","https://www.wikipedia.org"))
  val grid=GridLayout(this).apply{columnCount=4}
  for((label,icon,url) in shortcuts){
   val cell=LinearLayout(this).apply{orientation=LinearLayout.VERTICAL;gravity=Gravity.CENTER
    setPadding(0,dp(14),0,dp(6));background=rippleBg();isClickable=true;setOnClickListener{load(url)}}
   val bmp=try{BitmapFactory.decodeStream(assets.open("shortcuts/$icon.png"))}catch(e:Exception){null}
   val disc=FrameLayout(this).apply{background=GradientDrawable().apply{shape=GradientDrawable.OVAL;setColor(card())}}
   if(bmp!=null)disc.addView(ImageView(this).apply{setImageBitmap(bmp);scaleType=ImageView.ScaleType.FIT_CENTER},
    FrameLayout.LayoutParams(dp(30),dp(30),Gravity.CENTER))
   cell.addView(disc,LinearLayout.LayoutParams(dp(56),dp(56)))
   cell.addView(TextView(this).apply{text=label;textSize=12f;gravity=Gravity.CENTER;setTextColor(fg())},
    LinearLayout.LayoutParams(-1,-2).apply{topMargin=dp(6)})
   grid.addView(cell,GridLayout.LayoutParams().apply{width=0;height=-2
    columnSpec=GridLayout.spec(GridLayout.UNDEFINED,1f)})}
  box.addView(grid,LinearLayout.LayoutParams(-1,-2).apply{topMargin=dp(16)})
  val history=list("history")
  if(history.length()>0){
   val last=history.optJSONObject(history.length()-1)
   val title=last?.optString("title")?:""; val url=last?.optString("url")?:""
   if(url.isNotEmpty()){
    box.addView(TextView(this).apply{text="Continue browsing";textSize=16f;typeface=Typeface.DEFAULT_BOLD;setTextColor(fg())},
     LinearLayout.LayoutParams(-1,-2).apply{topMargin=dp(28);bottomMargin=dp(10)})
    val row=LinearLayout(this).apply{orientation=LinearLayout.VERTICAL
     background=GradientDrawable().apply{cornerRadius=dp(16).toFloat();setColor(card())}
     setPadding(dp(16),dp(14),dp(16),dp(14));isClickable=true;setOnClickListener{load(url)}}
    row.addView(TextView(this).apply{text=title.ifBlank{url};textSize=15f;setTextColor(fg());maxLines=1;ellipsize=android.text.TextUtils.TruncateAt.END})
    row.addView(TextView(this).apply{text=display(url);textSize=13f;setTextColor(muted());maxLines=1;ellipsize=android.text.TextUtils.TruncateAt.END})
    box.addView(row,LinearLayout.LayoutParams(-1,-2))}}
  return box}
 private fun showNewTab(show:Boolean){
  if(show){newTabPage.removeAllViews();newTabPage.addView(buildNewTab())}
  newTabPage.visibility=if(show)View.VISIBLE else View.GONE}
 private fun parse(input:String):String{val t=input.trim(); if(t.isEmpty())return "mithu://newtab"
  if(t.contains("://")||t.startsWith("about:")||t.startsWith("data:"))return t
  if(!t.contains(' ')&&t.contains('.'))return "https://$t"
  return "https://duckduckgo.com/?q="+Uri.encode(t)}
 private fun display(u:String):String{
  if(u.isBlank()||u=="about:blank"||u=="mithu://newtab")return ""
  return u.removePrefix("https://").removePrefix("http://").removeSuffix("/")}
 private fun list(key:String):JSONArray=try{JSONArray(prefs.getString(key,"[]"))}catch(e:Exception){JSONArray()}
 private fun saveList(key:String,a:JSONArray){prefs.edit().putString(key,a.toString()).apply()}
 private fun addEntry(key:String,title:String,url:String){if(url.startsWith("mithu://")||url=="about:blank")return;val a=list(key)
  for(i in a.length()-1 downTo 0)if(a.optJSONObject(i)?.optString("url")==url)a.remove(i)
  a.put(JSONObject().put("title",title).put("url",url).put("time",System.currentTimeMillis()))
  while(a.length()>500)a.remove(0); saveList(key,a)}
 private fun recordHistory(){val t=tabs.getOrNull(current)?:return
  if(!t.incognito&&t.title.isNotBlank())addEntry("history",t.title,t.url)}
 private fun openTab(url:String,incognito:Boolean,load:Boolean=true){
  tabs.add(Tab(url,if(incognito)"Private Tab" else "New Tab",incognito));current=tabs.lastIndex
  if(load)load(url) else {showNewTab(url=="mithu://newtab");address.setText(display(url));refresh()}}
 private fun selectTab(i:Int){if(i !in tabs.indices)return;current=i;load(tabs[i].url)}
 private fun closeTab(i:Int){if(i !in tabs.indices)return;tabs.removeAt(i)
  if(tabs.isEmpty())openTab("mithu://newtab",false) else selectTab(minOf(i,tabs.lastIndex))}
 private fun load(u:String){val t=tabs.getOrNull(current)?:return;t.url=u
  address.setText(display(u));address.clearFocus()
  if(u=="mithu://newtab"){t.title="New Tab";showNewTab(true);progress.visibility=View.GONE}
  else{showNewTab(false);navigator.navigate(u)}
  refresh()}
 private fun refresh(){tabsBtn.text=tabs.size.toString();tabSlot.contentDescription="Tabs: ${tabs.size}"
  backBtn.isEnabled=navigator.canGoBack;backBtn.setColorFilter(if(backBtn.isEnabled)fg() else muted())
  fwdBtn.isEnabled=navigator.canGoForward;fwdBtn.setColorFilter(if(fwdBtn.isEnabled)fg() else muted())}
 private fun bookmarkCurrent(){val t=tabs.getOrNull(current)?:return
  if(t.url.startsWith("http")){addEntry("bookmarks",t.title,t.url);toast("Bookmarked")}}
 private fun rounded(color:Int,radius:Int)=GradientDrawable().apply{cornerRadius=dp(radius).toFloat();setColor(color)}
 // Chrome-style tab switcher (owner screenshot 2026-12-23): full screen,
 // "+" new-tab button, tab-count / grid pill and overflow on top, a
 // "Search your tabs" pill, then a two-column grid of cards. Each card
 // is favicon + title + close over a page thumbnail; the current tab's
 // card is filled with the light-blue selected colour.
 private fun showTabs(){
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
   setOnClickListener{dlg.dismiss();openTab("mithu://newtab",false)}},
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
    0->openTab("mithu://newtab",true)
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
   val title=(if(t.incognito)"Private · " else "")+t.title.ifBlank{display(t.url).ifBlank{"New Tab"}}
   val box=LinearLayout(this).apply{orientation=LinearLayout.VERTICAL;isClickable=true;isFocusable=true
    background=rounded(if(sel)selBg else cardBg,24);contentDescription=title
    setOnClickListener{dlg.dismiss();selectTab(i)}}
   val head=LinearLayout(this).apply{orientation=LinearLayout.HORIZONTAL;gravity=Gravity.CENTER_VERTICAL
    setPadding(dp(12),0,dp(2),0)}
   head.addView(TextView(this).apply{text=title.trim().firstOrNull()?.uppercase()?:"M";textSize=13f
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
   // Servo's embedding API exposes no page snapshot or favicon yet, so
   // the card body shows the address (or the private placeholder).
   thumbBox.addView(TextView(this).apply{text=if(t.incognito)"Private tab" else display(t.url).ifBlank{"New Tab"}
     textSize=15f;gravity=Gravity.CENTER;setTextColor(muted());setPadding(dp(12),dp(12),dp(12),dp(12))},
     FrameLayout.LayoutParams(-1,-1))
   box.addView(thumbBox,LinearLayout.LayoutParams(-1,0,1f).apply{
    leftMargin=dp(8);rightMargin=dp(8);bottomMargin=dp(8)})
   return box}
  rebuild={
   gridBox.removeAllViews()
   val shown=tabs.indices.filter{i->query.isEmpty()||tabs[i].title.lowercase().contains(query)||
    tabs[i].url.lowercase().contains(query)}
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
 private fun notYet(what:String)=toast("$what is not available in the Servo edition yet")
 private fun showMenu(anchor:View){
  val items=listOf("New tab","New private tab","History","Downloads","Bookmarks","☆ Add bookmark","Share","Find in page",
   "Desktop site","Zoom","Dark mode: ${if(dark)"On" else "Off"}",
   "Site permissions","Clear browsing data","Settings","Help & feedback","About Mithu")
  sheet("",items){id->when(id){
   0->openTab("mithu://newtab",false);1->openTab("mithu://newtab",true)
   2->showList("history","History");3->showList("downloads","Downloads");4->showList("bookmarks","Bookmarks")
   5->bookmarkCurrent()
   6->share();7->notYet("Find in page")
   8->notYet("Desktop site");9->notYet("Zoom")
   10->{dark=!dark;prefs.edit().putBoolean("dark",dark).apply();recreate()}
   11->showPermissions();12->clearData();13->showSettings()
   14->load("https://github.com/foisalislambd/mithu/issues");15->showAbout()}}}
 private fun share(){val t=tabs.getOrNull(current)?:return;if(!t.url.startsWith("http"))return
  startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).apply{type="text/plain";putExtra(Intent.EXTRA_TEXT,t.url)
   putExtra(Intent.EXTRA_SUBJECT,t.title)},"Share"))}
 private fun showPermissions(){val origin=tabs.getOrNull(current)?.url?:""
  AlertDialog.Builder(this).setTitle("Site permissions").setMessage("Site: $origin\n\nThe Servo edition does not expose per-site camera, microphone or location prompts yet.")
   .setPositiveButton("App settings"){_ ,_->startActivity(Intent(android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS,Uri.parse("package:$packageName")))}
   .setNegativeButton("Close",null).show()}
 private fun clearData(){
  AlertDialog.Builder(this).setTitle("Clear browsing data")
   .setMessage("History, bookmarks and download records will be cleared. Servo site data cannot be cleared from the app yet.")
   .setPositiveButton("Clear"){_ ,_->saveList("history",JSONArray());saveList("bookmarks",JSONArray());saveList("downloads",JSONArray());toast("Cleared")}
   .setNegativeButton("Cancel",null).show()}
 private fun showSettings(){val labels=listOf("Dark mode: ${if(dark)"On" else "Off"}",
   "Search engine: DuckDuckGo","Clear browsing data","About Mithu")
  sheet("Settings",labels){w->when(w){
   0->{dark=!dark;prefs.edit().putBoolean("dark",dark).apply();recreate()}
   1->toast("DuckDuckGo");2->clearData();3->showAbout()}}}
 private fun showAbout(){
  val version=try{packageManager.getPackageInfo(packageName,0).versionName}catch(e:Exception){"0.3.14"}
  val box=LinearLayout(this).apply{orientation=LinearLayout.VERTICAL;setPadding(dp(24),dp(16),dp(24),dp(8));gravity=Gravity.CENTER_HORIZONTAL}
  box.addView(ImageView(this).apply{setImageResource(resources.getIdentifier("ic_launcher","mipmap",packageName))},LinearLayout.LayoutParams(dp(96),dp(96)))
  box.addView(TextView(this).apply{text="Mithu";textSize=24f;gravity=Gravity.CENTER})
  box.addView(TextView(this).apply{text="Version $version\nServo engine edition.\n\nDeveloper: Foisal Islam\nWebsite: github.com/foisalislambd/mithu\nLicence: Apache-2.0\n\nCopyright © 2026 Foisal Islam";gravity=Gravity.CENTER})
  AlertDialog.Builder(this).setTitle("About Mithu").setView(box)
   .setPositiveButton("Website"){_ ,_->load("https://github.com/foisalislambd/mithu")}
   .setNeutralButton("Licence"){_ ,_->load("https://www.apache.org/licenses/LICENSE-2.0")}
   .setNegativeButton("Close",null).show()}
}
