const menu = document.querySelector('.menu');
const links = document.querySelector('#links');
document.documentElement.classList.add('interactive');

function setMenu(open) {
  links.classList.toggle('open', open);
  menu.setAttribute('aria-expanded', String(open));
}

menu.addEventListener('click', (event) => {
  const opening = !links.classList.contains('open');
  setMenu(opening);
  if (opening && event.detail === 0) links.querySelector('a').focus();
});
document.querySelector('nav').addEventListener('focusout', (event) => {
  if (!event.currentTarget.contains(event.relatedTarget)) setMenu(false);
});
document.addEventListener('click', (event) => {
  if (!menu.contains(event.target)) setMenu(false);
});
document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape' && links.classList.contains('open')) {
    setMenu(false);
    menu.focus();
  }
});

const switcher = document.querySelector('.switcher');
if (switcher) {
  const trigger = switcher.querySelector('button');
  const list = switcher.querySelector('ul');

  function setProjects(open) {
    if (open) setMenu(false);
    list.hidden = !open;
    trigger.setAttribute('aria-expanded', String(open));
  }

  switcher.querySelector('.brand').addEventListener('pointerenter', (event) => {
    if (event.pointerType === 'mouse') setProjects(true);
  });
  switcher.addEventListener('pointerleave', (event) => {
    if (event.pointerType === 'mouse' && !switcher.querySelector(':focus-visible')) setProjects(false);
  });
  trigger.addEventListener('click', () => setProjects(list.hidden));
  switcher.addEventListener('focusout', (event) => {
    if (event.relatedTarget !== trigger && !list.contains(event.relatedTarget)) setProjects(false);
  });
  document.addEventListener('click', (event) => {
    if (!trigger.contains(event.target)) setProjects(false);
  });
  document.addEventListener('keydown', (event) => {
    if (event.key === 'Escape' && !list.hidden) {
      setProjects(false);
      trigger.focus();
    }
  });
}

// The same build also opens as local HTML without a web server.
if (location.protocol === 'file:') {
  for (const a of document.querySelectorAll('a[href]')) {
    if (a.protocol !== 'file:' || a.getAttribute('href').startsWith('#')) continue;
    if (a.pathname.endsWith('/dispatcher')) a.pathname += '.html';
    if (a.pathname.endsWith('/')) a.pathname += 'index.html';
  }
}

// Old bookmarks refer to sections that now live on the product page.
const project = document.querySelector('#projects a.project');
if (project) {
  function followBookmark() {
    if (['#dispatcher', '#install', '#features', '#faq'].includes(location.hash)) {
      location.replace(project.href + location.search + location.hash);
    }
  }
  window.addEventListener('hashchange', followBookmark);
  followBookmark();
}
